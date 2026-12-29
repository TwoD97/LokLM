---
title: 'Testing native LokLM against Electron'
description: 'A translated bridge report came back with a sentence about Berlin. A chat about Vienna went astray too. The bugs were in different versions of LokLM.'
lang: 'en'
translationKey: 'rust-tests'
pubDate: 2026-12-29
tags: ['local-ai', 'research', 'architecture']
---

We asked LokLM to translate a bridge inspection report into German. The file picker showed the right document. The translated file even had the right name. Its contents began with a statement about Berlin being the capital.

That happened in Electron v0.7.4, the version we use as a reference for the Rust rewrite. A test that checked only the filename would have passed. A test that required the two apps to produce the same text would have penalised the one that read the right file.

## How we pair a test

We build Electron from the tagged source. For a test like renaming a workspace, we start each app with its own copy of the same encrypted test account. We rename the workspace, close the app and open it again. Did the new name stick? Is the document still there? No model needs to run for that check.

For the translation and Chat examples here we used synthetic documents on one RTX 5090 with Qwen3.5-4B Q4_K_M. We care about which facts make it into the answer, which passages support them and what survives a restart. Matching the wording alone tells us very little.

## The document in the other workspace

Leave a workspace with a note about Berlin open. In the translation picker, choose the bridge report from another workspace. Electron lists the documents from the selected workspace but fetches the text from the active one. The native app uses the picker selection for the read as well.

We found less subtle problems in our own interface. Chat printed internal document and passage identifiers in the middle of answers. The saved sources heading stayed in English in the German interface. We fixed both.

## A citation for the wrong city

We started with Vienna, then asked about Hamburg, Dresden, Tallinn, Porto, Lyon, Graz and Bremen. Each city in the test library has a made-up dispatch code. At the end we asked for the code of the first city we’d asked about in this conversation.

Electron returned Vienna’s code, **BETA-60**. The first native build we tested returned **ALPHA-47** with a citation. Following it took us to the Berlin document in the same library. Berlin had also come up in a separate chat, but the code came from the shared library. We saw no evidence of a leak between chats.

## Getting back to Vienna

The keyword search had taken “the first city I asked about” literally. The word it needed was missing. Like Electron, native LokLM can now ask the chat model to turn a follow-up into a search query that makes sense on its own.

There’s a catch. The model doing the rewrite only sees a few recent questions. By the time you ask about the first city, Vienna may already be out of view. For an explicit reference to the first question, native search can go back to that question directly.

We tried six cities in English, six in German and eight in English. On all three final questions, both apps named Vienna, gave **BETA-60** and cited the Vienna document.

## What we’d have missed by checking only the last answer

Right after Vienna we asked about Hamburg. Both apps repeated Vienna’s code in all three conversations. Hamburg’s code is **GAMMA-61**. That mistake is still there.

The native reply to the Hamburg question shows a reference as plain text. The passage it names wasn’t supplied for that turn, so the app doesn’t turn it into a link or save it as a source. The reply itself still counts as complete.

That gives us two separate things to test. Does the reference point to a passage the model received? When you [read the passage](/en/blog/pdf-ai-source-checking), does it actually answer your question? The original Berlin answer passed the first check and failed the second.

The native build is unreleased and currently limited to RTX 50 series cards. We also [measured how long it takes to produce an answer](/en/blog/quiz-and-chat-latency).
