---
title: 'Why we’re rewriting LokLM in Rust'
description: 'Follow a citation from a chat back to a PDF to see what Electron handles well, what we’re moving into Rust and where the native app still falls short.'
lang: 'en'
translationKey: 'rust-intro'
pubDate: 2026-12-29
tags: ['local-ai', 'architecture', 'privacy']
---

Suppose you correct a PDF and save it under the same name. A week later you open an old chat and click a citation. The file is there. So is the page. How do you know you’re looking at the evidence the model had?

That click is a useful way to explain the rewrite. It involves a saved answer, a passage in an encrypted workspace and a file that can change independently of both. It also involves a window you can lock while the page is loading.

## What we have in Electron

Electron lets us build the reader and chat in React and give them a narrow interface to desktop services. Expensive work can live outside the window. A separate process owns the models and sends chunks of an answer back as they become available.

There’s already plenty of native code here. The Electron app calls llama.cpp through a Node.js binding. Rewriting the app in Rust doesn’t by itself make the model any quicker at choosing the next word.

We had a good reason to move work out of the main process. Parsing a book-length PDF used to tie it up. Putting the parser in a worker let the main process get on with handling the window. The same worker also manages the language model, the model that turns text into vectors and the one that ranks passages.

## The cost of passing work around

Consider a reply that arrives late. It travels from the model process to the main process and back across the bridge to the window. The app has to keep track of which request it belongs to. If you’ve locked the workspace in the meantime, that reply mustn’t put private text back on screen.

We’re putting session rules, storage and source checks together in a Rust core. That gives us a place to test a question like “does this citation still match this revision?” against a database without starting a desktop window. There’s still a boundary between the core and the interface. [Here’s what crosses it when you open a PDF.](/en/blog/inside-native-loklm)

## Why Rust on both sides?

A lock looks simple until you unlock again. A check that asks “is the workspace open?” would now say yes. It would also let a result from the previous session through. We need to ask whether the *same* session is still open.

In Rust we give each job a ticket with the session number it started under. Locking advances that number. The old ticket stays invalid even after you unlock. We can test that sequence in the core, including what happens if an earlier unlock is still in progress.

The desktop side can call the core directly. We can also compile Rust for the interface using WebAssembly. That still leaves us with messages to handle and an interface to build again. In particular we have to go back through the small details of the React app, down to what happens when you interrupt a request.

## What changes on your desk

You choose a GPU on first setup. The native app can reuse that choice to prepare models when you unlock it again. With the models installed locally you can still work offline. The vault and workspace databases stay encrypted. Citations still lead back to indexed passages, even when the matching PDF is missing.

The native app is unreleased. The current Windows build only runs on RTX 50 series cards. Our [follow-up test](/en/blog/testing-loklm-against-electron) now gets Vienna and its source right. Ask about Hamburg straight after Vienna, though, and both apps still repeat Vienna’s code.

The Electron app is available for Windows and Linux as [LokLM 0.7.5](https://github.com/TwoD97/LokLM/releases/tag/v0.7.5). Its installers replace the unavailable 0.7.4 downloads.

Also in this series, we [time Quiz and Chat](/en/blog/quiz-and-chat-latency) and [trace what happens to a copy of your account](/en/blog/copying-your-account).
