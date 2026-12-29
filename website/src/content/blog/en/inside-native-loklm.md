---
title: 'Inside native LokLM, from citation to PDF page'
description: 'A PDF preview can fail even when the passage is readable. Here’s where WebAssembly, Tauri, the Rust core and a separate PDF process come in.'
lang: 'en'
translationKey: 'rust-architecture'
pubDate: 2026-12-29
tags: ['local-ai', 'architecture', 'pdf']
---

There’s a small race hiding in a PDF viewer. Open a file, check that it’s the right version, then ask another process to open it by name. What happens if something replaces the file between those two reads?

In the native LokLM app we hand the PDF renderer the bytes we just checked. It never needs that second read. Here’s how those bytes get there.

## A window written in Rust

The interface uses Leptos, a Rust framework. We compile it to WebAssembly and run it in the webview hosted by Tauri. Opening a citation sends a request across the Tauri bridge. It identifies the document, passage, revision and page.

One detail matters more than the choice of framework. The desktop app gets the path from the workspace. A request to view a passage shouldn’t double as permission to open an arbitrary file.

## Two ways a document can change

The Rust core can read the current document revision from the workspace database. If that revision has moved on since the request, the desktop app rejects the stale request.

The file on disk can also change while the database stays exactly as it was. So the app reads the local PDF and compares its hash with the one on record. If the file has changed, we can still show the indexed text without presenting a page from the wrong edition as evidence.

## What runs in a separate process

PDF.js handles the page layout in a worker process. On Windows we put a memory limit on that process. If the limit can’t be applied, the preview stops there. After rendering, the app checks that the session is still valid before returning the result. You might have locked it while the page was loading.

Speech has its own pipeline. FFmpeg decodes audio. A separate worker runs Whisper for transcription and can distinguish speakers. Keeping these tools comes with a packaging cost. We still have to ship and check the speech libraries and PDF assets, including fonts.

## What happens if a page takes too long?

On Windows the PDF preview process gets a 768 MiB memory limit. Optical character recognition on a PDF has a separate 1,536 MiB limit. We set these limits as safeguards. A typical page may use much less.

Preview also has a 15-second deadline. A decoder can spend a long time on a page without using much memory. Conversely, an image can demand a large allocation well before a timer fires. A separate process lets the desktop app enforce a budget for that job without applying the same ceiling to everything else in the window.

If you can read the passage and the page is blank, check the linked file first. Is it still where it was at import? Did someone save it again? Even a change that leaves the words intact can change the file hash.

## Where does the language model fit?

Local text generation takes another route. Rust calls llama.cpp with CUDA. Following a citation in a saved chat doesn’t require the model to generate anything again.

The native app is unreleased and the current Windows build requires an RTX 50 series card. Next up, [how we test it against Electron](/en/blog/testing-loklm-against-electron).
