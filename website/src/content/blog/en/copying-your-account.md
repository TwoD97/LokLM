---
title: 'What comes with a copy of your LokLM account?'
description: 'An old chat can still cite the right passage even if a fresh search gives different results. A look inside the vault, workspace databases and search index.'
lang: 'en'
translationKey: 'rust-copy'
pubDate: 2026-12-29
tags: ['local-ai', 'privacy', 'architecture']
---

Here’s a poor test of an account copy. Ask the same question you asked last week and see if you get the same answer.

Try opening last week’s conversation instead. Can you read the answer? Follow its citation? Find the passage it refers to? Those checks tell you something about the records that made the trip. Asking again also tests a search index that may have been rebuilt from scratch.

This is how the copy works in the unreleased native app. The current Windows build requires an RTX 50 series card. There’s nothing you need to change in your existing account.

## Why a vault file isn’t enough

The encrypted vault holds preferences, organiser data and a list of workspaces. It also holds the keys for those workspaces, each protected separately. The passages you imported and the chats you saved live in encrypted databases, one per workspace.

For a current v6 vault, the Rust code can use the existing workspace keys and the same SQLCipher database format as Electron. It needs both halves. If a listed workspace has no matching database, creating an empty one would leave you with a reassuringly familiar project name and none of your work. The copy check rejects that case.

## Why we leave the original alone

The old app needs to be closed first. Imagine creating a workspace while a copy is in progress. The copy could pick up a list that includes the new workspace but miss its database.

LokLM stages the copy in a separate directory. It checks file hashes and verifies the workspace databases with the keys from the copied vault. Only after those checks does the copy appear at the requested destination. An existing destination is refused.

This is especially useful when the vault format changes. If a conversion fails, the original account is still there in the format the old app understands.

## The difference between a passage and a page

With a v6 vault and matching databases, your saved chats, citations, quizzes, folders, tags and indexed passages carry over. A linked PDF stays wherever you put it.

Move that PDF away and the stored passage can still be readable. The [page preview](/en/blog/inside-native-loklm) needs the matching file. An account copy alone won’t give you an archive of all your source documents.

## A search index we can rebuild

Say you know the exact name of a pump. The library can look that up using the full-text index in SQLite. If all you remember is that the document explained how water reaches a reservoir, you might try a search by meaning instead.

For that search an embedding model turns passages into lists of numbers called vectors. Electron’s LanceDB index pairs vectors with identifiers pointing back to documents and passages. The text itself lives elsewhere.

The native app doesn’t convert the LanceDB index. It can calculate fresh vectors from the passages in the workspace database without parsing or replacing the original files. It records progress against the embedding model used. If a run stops, another pass with the same model can pick up the missing entries.

Change the model or the way results are ranked and a different passage might come first. That’s why opening an old citation and running a new search are worth checking separately.

## Older accounts have limits

Converting a v4 or v5 vault requires explicit consent. A v5 copy retains the workspace list and needs the corresponding separate databases. A v4 copy starts with an empty list. It can’t reconstruct projects from the old archive. Both start with empty global settings.

The current build also refuses vault files larger than 32 MiB. That limit applies to the vault file itself, independently of the size of your document collection.

Back to [why we’re rewriting LokLM in Rust](/en/blog/why-loklm-rust).
