use super::*;
use generation_provider::{Generator, OllamaGenerator};
use loklm_core::{
    follow_up,
    provider_settings::ProviderSettings,
    qa::{HistoryMessage, Role},
};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
};

fn user() -> HistoryMessage {
    HistoryMessage {
        role: Role::User,
        content: "Vienna train".into(),
    }
}

#[test]
fn navigation_retires_in_flight_chat_but_leaves_other_work_alone() {
    let sessions = Sessions::default();
    sessions.publish(0).unwrap();
    let switch = Request::SelectConversation {
        workspace: 1,
        id: 2,
        before: None,
    };
    for chat in [true, false] {
        let ticket = sessions.ticket().unwrap();
        let active = Mutex::new(Some(ActiveRequest {
            ticket: ticket.clone(),
            chat,
        }));
        let output = follow_up::contextualize(
            &[user()],
            "And its code?",
            &ticket,
            Some(|_: &str, _, child: &Ticket| {
                retire_chat_on_navigation(&active, &Request::RefreshWorkspace { workspace: 1 });
                child.check().unwrap();
                retire_chat_on_navigation(&active, &switch);
                assert_eq!(child.check().is_err(), chat);
                Ok("Vienna train code?".into())
            }),
            |_| panic!(),
        );
        assert_eq!(matches!(output, Err(Error::Revoked)), chat);
    }
}

#[test]
fn ollama_rewrite_uses_selected_model_and_buffered_raw_generation() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let settings = ProviderSettings {
        base_url: format!("http://{}", listener.local_addr().unwrap()),
        request_timeout_ms: 3000,
        ..Default::default()
    };
    let provider = Generator::Ollama(Arc::new(
        OllamaGenerator::new(&settings, "synthetic").unwrap(),
    ));
    let server = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(&socket);
        let mut size = None;
        for line in reader.by_ref().lines() {
            let line = line.unwrap().to_lowercase();
            if line.is_empty() {
                break;
            }
            if let Some(length) = line.strip_prefix("content-length: ") {
                size = Some(length.parse::<usize>().unwrap());
            }
        }
        let mut bytes = vec![0; size.unwrap()];
        reader.read_exact(&mut bytes).unwrap();
        let request: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(request["model"], "synthetic");
        assert_eq!(request["options"]["num_predict"], 96);
        assert!(
            request["prompt"]
                .as_str()
                .unwrap()
                .contains("User: Vienna train")
        );
        let response = "{\"response\":\"Vienna \"}\n{\"response\":\"train code?\",\"done\":true}\n";
        write!(
            socket,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}",
            response.len()
        )
        .unwrap();
    });
    let sessions = Sessions::default();
    sessions.publish(0).unwrap();
    let output = follow_up::contextualize(
        &[user()],
        "And its code?",
        &sessions.ticket().unwrap(),
        Some(|prompt: &str, limit, child: &Ticket| {
            provider.generate_rewrite("", prompt, limit, child)
        }),
        |_| panic!("unexpected fallback"),
    );
    server.join().unwrap();
    assert_eq!(output.unwrap(), "Vienna train code?");
}

#[test]
fn completed_answers_and_interruption_notes_match_chat_turn_in_both_languages() {
    use loklm_core::qa::{
        self,
        Language::{De, En},
    };
    for (language, refusal, cancelled, failed) in [
        (
            En,
            "I don’t have enough information to answer this question.",
            "Answer interrupted.",
            "The answer could not be completed.",
        ),
        (
            De,
            "Mir liegen nicht genügend Informationen vor, um diese Frage zu beantworten.",
            "Antwort wurde unterbrochen.",
            "Die Antwort konnte nicht abgeschlossen werden.",
        ),
    ] {
        assert_eq!(qa::refusal(language), refusal);
        for body in [
            refusal,
            answers::context_refusal(language),
            "A statement",
            "Wrong [doc:999, chunk:888]",
        ] {
            answers::require_body(body, language).unwrap();
        }
        let empty = answers::require_body("  \n", language).unwrap_err();
        for (error, note) in [
            (Error::Revoked, cancelled),
            (empty, failed),
            (Error::Invalid("token limit".into()), failed),
            (Error::ProviderUnavailable("offline".into()), failed),
        ] {
            let mut body = "Partial".to_owned();
            answers::mark_interrupted(&mut body, language, &error);
            assert_eq!(body, format!("Partial\n\n_[{note}]_"));
            body.clear();
            answers::mark_interrupted(&mut body, language, &error);
            assert_eq!(body, format!("_[{note}]_"));
        }
    }
}

#[test]
fn ollama_length_stop_cannot_complete_an_ordinary_chat_answer() {
    use crate::answers::Provider;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let settings = ProviderSettings {
        base_url: format!("http://{}", listener.local_addr().unwrap()),
        request_timeout_ms: 3000,
        ..Default::default()
    };
    let provider = Generator::Ollama(Arc::new(
        OllamaGenerator::new(&settings, "synthetic").unwrap(),
    ));
    let server = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(&socket);
        let mut size = None;
        for line in reader.by_ref().lines() {
            let line = line.unwrap().to_lowercase();
            if line.is_empty() {
                break;
            }
            if let Some(length) = line.strip_prefix("content-length: ") {
                size = Some(length.parse::<usize>().unwrap());
            }
        }
        let mut bytes = vec![0; size.unwrap()];
        reader.read_exact(&mut bytes).unwrap();
        let response = r#"{"message":{"content":"Half"},"done":true,"done_reason":"length"}"#;
        write!(
            socket,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}",
            response.len()
        )
        .unwrap();
    });
    let sessions = Sessions::default();
    sessions.publish(0).unwrap();
    let input = serde_json::from_value(
        json!({"contextTokens":4096,"question":"Q","language":"en","hits":[]}),
    )
    .unwrap();
    let plan = loklm_core::context_budget::plan(&input).unwrap();
    let mut body = String::new();
    let err = provider
        .ordinary(
            "system",
            "question",
            &[],
            &plan,
            &sessions.ticket().unwrap(),
            &mut |text| {
                body.push_str(text);
                Ok(())
            },
        )
        .unwrap_err();
    server.join().unwrap();
    assert_eq!(body, "Half");
    assert!(err.to_string().contains("generation limit"));
}
