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

We started a fresh conversation with Vienna, then asked about Hamburg, Dresden, Tallinn, Porto and Lyon. Each city in the test documents has a made-up dispatch code. Later we asked for the code of the first city we’d asked about in this conversation.

Electron returned Vienna’s code, **BETA-60**. Native returned **ALPHA-47** with a citation. That code belongs to Berlin, a city we’d asked about in a different conversation.

On this machine Electron can use the chat model to turn a follow-up into a search query. Native uses a keyword rule. Searching for “the first city I asked about” left out the one word the search needed, Vienna.

That case is still open. A citation can help you catch the error if you [check the passage](/en/blog/pdf-ai-source-checking). It can’t tell you whether we looked up the right city.

## A difference we want to keep

Sometimes an answer refers to a passage that wasn’t even supplied to the model for that turn. Electron shows the internal reference as text with no warning. In the native app we mark the answer as incomplete.

Would that check catch the Vienna mistake? Only if the Berlin passage were missing from the material offered to the model. Once search has put Berlin on the list, a perfectly valid reference can support an answer to a different question.

That’s why it helps to record the question, expected fact and citations separately. A failed check for BETA-60 tells us we have a bug. Seeing the source for ALPHA-47 tells us where to start looking.

The native build is unreleased and currently limited to RTX 50 series cards. We also [measured how long it takes to produce an answer](/en/blog/quiz-and-chat-latency).
