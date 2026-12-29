---
title: 'Why a quiz took nearly three minutes'
description: 'We timed two slow paths in native LokLM. Quiz kept checking an entire vocabulary. Chat kept setting up the same model context before it could start answering.'
lang: 'en'
translationKey: 'rust-speed'
pubDate: 2026-12-29
tags: ['local-ai', 'hardware', 'architecture']
---

The question was “Which station was commissioned in 1964?” It was one of 25 questions we generated from a made-up water network. The deck took nearly three minutes to arrive. We got the same questions in under 17 seconds once we changed how the decoder picked a token.

Every measurement here used one RTX 5090, Qwen3.5-4B Q4_K_M and synthetic documents. Both sides of each comparison are native LokLM builds. The app is unreleased and the current Windows build only runs on RTX 50 series cards. These figures don’t predict performance on another machine or tell us how fast Electron is.

## The cheapest question to ask first

For Quiz we need to know where a question ends, which strings are possible answers and which answer is correct. A grammar restricts what the model can write at each step so we can read those fields back.

The model scores possible next tokens, the pieces of text it can emit. We were running roughly 248,000 candidates through the grammar at every step. Then we picked the highest scoring survivor.

Suppose a closing bracket has the highest score in the entire vocabulary. Can it go here? If it can, there’s no point checking how many other tokens would also fit. None can beat it. We now try the top candidate first and fall back to the full filter if the grammar rejects it.

That shortcut depends on the selection rule. We’re always taking the best legal token here. A sampler that draws at random from several alternatives would need to know more about the other candidates.

## Timing a deck

We started the clock just before estimating deck size and stopped when generation returned the questions. This includes creating the deck. Both documents were already imported.

| Synthetic document | Before | After |
| --- | ---: | ---: |
| Water network, English | 161.9 s | 16.5 s |
| City library, German | 117.0 s | 12.8 s |

We compared the questions independently of their order. All 44 matched on wording, options, correct answer, explanation and source passage IDs.

These are individual runs. A later check on the same RTX 5090 with Qwen3.5-4B Q4_K_M and the same synthetic documents took 24.9 and 16.2 seconds respectively. There’s a good deal more variation here than the decimal places suggest.

## The wait before Chat says anything

Chat had a different problem. Once search has found possible sources, a BGE reranker scores each passage against your question. We were creating and destroying a model context for every pair. Electron already handled an entire list with one context.

The Rust implementation now reuses a context for the duration of a request. Each passage still gets its own score. We also changed ordinary greedy decoding without penalties. We read the model’s scores directly to find the first maximum, saving an allocation and an entry for every token in the vocabulary. That change leaves the grammar path alone.

## Timing the first piece of text

We ran both versions in one process on the same RTX 5090 with Qwen3.5-4B Q4_K_M and the reranker loaded. We scored 40 synthetic station passages and used a fixed prompt containing ten passages for generation. After one warm-up per version we ran six pairs, alternating which version went first. Here are the medians.

| Measure | Before | After |
| --- | ---: | ---: |
| Reranking | 1,359 ms | 206 ms |
| Start of reranking to first output | 1,760 ms | 588 ms |
| Streaming tokens per second | 200.38 | 253.22 |

The streaming rate covers the 64 intervals between the first and last of 65 tokens. Every run returned the same scores and the same answer, down to its three citations.

The first output here is a callback from the generator. Search, assembling chat history, checking the finished answer and painting text in the window all sit outside this benchmark. We check accuracy separately. In our [city tests](/en/blog/testing-loklm-against-electron) the fix brought back Vienna with the right citation. Both apps still give Vienna’s code when asked about Hamburg next.
