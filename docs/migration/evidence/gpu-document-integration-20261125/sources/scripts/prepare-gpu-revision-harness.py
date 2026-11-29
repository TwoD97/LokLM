"""Derive a focused integration fixture from the accepted real-GPU IPC harness."""
from pathlib import Path

root = Path(__file__).resolve().parents[2]
old = root.parent/'loklm-rust-release/native/scripts/gpu-runtime-ui.mjs'
s = old.read_text()
s = s.replace("from '@playwright/test'", "from 'file:///C:/Users/denys/orca/workspaces/LokLM/loklm-rust-release/node_modules/@playwright/test/index.mjs'")
s = s.replace('const exe=resolve(build.executable)', 'let exe=resolve(build.executable)')
s = s.replace("const profiles={", "assert.equal(await fileHash(build.normalArtifact.path),build.normalArtifact.sha256)\nconst profiles={")
s = s.replace('executableSha256:build.sha256,harnessSha256:', 'executableSha256:build.sha256,normalExecutableSha256:build.normalArtifact.sha256,harnessSha256:')
s = s.replace('function hasSyntheticPrice(answer,citations){', 'function hasSyntheticPrice(answer,citations){')
s = s.replace("const amount='(?:seven|sieben|7(?:[.,]00)?)'", "const amount=expectedPrice===7?'(?:seven|sieben|7(?:[.,]00)?)':'(?:eleven|elf|11(?:[.,]00)?)'")
s = s.replace("const sourceText='# Ausleihe", "let expectedPrice=7\nlet sourceText='# Ausleihe")
s = s.replace('Answer outside citation markers must explicitly state seven/sieben/7 Euro(s), EUR or €', 'Answer outside citation markers must state the current synthetic source price')
# Keep only the three models actually exercised by this revision fixture.
start = s.index('  qwen_embedding:')
end = s.index('\n', start)
s = s[:start]+s[end+1:]
start = s.index('async function interrupted(')
end = s.index('\ntry{\n  await launch()', start)
s = s[:start]+s[end:]
start = s.index('try{\n  await launch()')
end = s.index('\n}catch(error){failure=error}', start)
s = s[:start]+'''try{
  await launch()
  await ipc({action:'register',name:'Synthetic GPU revision acceptance',password})
  workspace=(await ipc({action:'create_workspace',name:'Synthetic GPU revised sources'})).status.workspace
  assert.ok(Number.isInteger(workspace))
  const imported=await ipc({action:'import'});assert.equal(imported.documents.length,1)
  documentId=imported.documents[0].id
  assert.equal(imported.documents[0].content_hash,originalSourceSha256)
  assert.deepEqual((await ipc({action:'search',query:semanticQuery})).hits,[])
  await selectDevice();await load('bge');await index('positive');await index(0)
  await load('reranker');await load('generator')
  const originalConversation=await fresh('Before document revision')
  const originalAnswer=await ask(originalConversation,semanticQuery)
  await checkAnswer(originalAnswer,'checked-native-bounded128')
  const oldIds=originalAnswer.value.hits.map(hit=>hit.chunk_id)
  const oldHistory=(await snapshot()).conversation_page.messages
  const before=await ipc({action:'document',workspace,document_id:documentId,offset:0})
  const staleDigest=(await ipc({action:'document_revision',workspace,document_id:documentId})).document_revision.digest
  const unchanged=await ipc({action:'refresh_document',workspace,document_id:documentId,revision:staleDigest})
  assert.equal(unchanged.revision_outcome,'unchanged')
  assert.deepEqual(unchanged.document_page.chunks,before.document_page.chunks)
  operations.push({operation:'unchanged-refresh',receipt:unchanged.revision_receipt,chunkIds:oldIds})
  await index(0)
  phases.push('actual-GPU-index-and-cited-answer-unchanged-refresh-keeps-index')

  sourceText='# Ausleihe\\n\\nDer Bibliotheksausweis kostet elf Euro. Die Bücherei öffnet morgens um neun Uhr.\\n'
  expectedPrice=11
  await writeFile(source,sourceText,'utf8')
  const revision=(await ipc({action:'document_revision',workspace,document_id:documentId})).document_revision.digest
  const changed=await ipc({action:'refresh_document',workspace,document_id:documentId,revision})
  assert.equal(changed.revision_outcome,'reindexed')
  assert.equal(changed.document_page.document.id,documentId)
  assert.equal(changed.document_page.document.content_hash,hash(Buffer.from(sourceText)))
  assert.match(changed.message,/Index this workspace/)
  assert.ok(changed.document_page.chunks.length>0)
  assert.ok(changed.document_page.chunks.every(chunk=>!oldIds.includes(chunk.chunk_id)))
  for(const chunk_id of oldIds)await denied({action:'source',workspace,chunk_id},/Database operation failed/)
  const retired=(await ipc({action:'select_conversation',workspace,id:originalConversation})).conversation_page.messages
  assert.deepEqual(retired.map(m=>[m.role,m.content]),oldHistory.map(m=>[m.role,m.content]))
  assert.deepEqual(retired.at(-1).citations,[])
  operations.push({operation:'changed-refresh',receipt:changed.revision_receipt,oldChunkIds:oldIds,newChunkIds:changed.document_page.chunks.map(c=>c.chunk_id),sourceSha256:hash(Buffer.from(sourceText)),historyTextPreserved:true,oldCitationsRetired:true})
  await denied({action:'refresh_document',workspace,document_id:documentId,revision:staleDigest},/changed/i)
  const notIndexed=await fresh('Revised source requires fresh vectors')
  let missing;try{await ask(notIndexed,semanticQuery)}catch(error){missing=error}
  assert.match(missing?.message??'',/^Invalid input: Index this workspace with the selected embedder first$/)
  assert.deepEqual(missing.parts,[])
  phases.push('changed-source-retires-old-chunks-citations-and-refuses-stale-vectors')

  await index('positive');await index(0)
  assert.deepEqual((await ipc({action:'search',query:semanticQuery})).hits,[])
  await checkAnswer(await ask(await fresh('Revised GPU answer'),semanticQuery),'checked-native-bounded128')
  assert.ok(answers.at(-1).citations.every(c=>!oldIds.includes(c.chunkId)))
  phases.push('GPU-reindex-new-price-and-only-current-source-citations')
  await close();await launch();await ipc({action:'unlock',password});await ipc({action:'select_workspace',id:workspace})
  const reopened=await snapshot()
  assert.equal(reopened.documents.length,1);assert.equal(reopened.documents[0].id,documentId)
  assert.equal(reopened.documents[0].content_hash,hash(Buffer.from(sourceText)))
  assert.deepEqual(reopened.status.models,{generator:false,embedding:false,reranker:false})
  assert.equal(reopened.status.gpu.selected,null)
  await selectDevice();await load('bge');await index(0);await load('reranker');await load('generator')
  await checkAnswer(await ask(await fresh('Restart revised GPU index'),semanticQuery),'checked-native-bounded128')
  assert.ok(answers.at(-1).citations.every(c=>!oldIds.includes(c.chunkId)))
  phases.push('encrypted-restart-preserves-new-revision-and-GPU-vector-binding')
  await close();exe=resolve(build.normalArtifact.path);await launch()
  await ipc({action:'unlock',password});await ipc({action:'select_workspace',id:workspace})
  const normalReopen=await snapshot()
  assert.deepEqual(normalReopen.status.models,{generator:false,embedding:false,reranker:false})
  assert.equal(normalReopen.status.gpu.build.compiled_gpu_backend,'cuda')
  assert.equal(normalReopen.documents[0].content_hash,hash(Buffer.from(sourceText)))
  const normalDocument=await ipc({action:'document',workspace,document_id:documentId,offset:0})
  assert.ok(normalDocument.document_page.chunks.length>0)
  assert.ok(normalDocument.document_page.chunks.every(c=>sourceText.includes(c.text)&&!oldIds.includes(c.chunk_id)))
  phases.push('normal-CUDA-executable-reopens-current-source-without-model-or-picker-adapters')
  assert.equal(await readFile(source,'utf8'),sourceText)
  assert.equal(errors.length,0);assert.equal(external.length,0)
''' + s[end:]
s = s.replace("unimplementedOriginalParityGates:['Original source refresh/reindex/replaceSource workflow is not implemented; import refusal does not establish refresh parity']", "unimplementedOriginalParityGates:['Normal OS picker, complete original routing and whole-application parity remain separate gates']")
s = s.replace("      'Cancellation/lock phase unclassified; no CUDA kernel preemption or latency target claimed',", "      'This focused integration does not repeat prior cancel/lock or replacement-picker acceptance',")
(root/'native/scripts/gpu-document-revisions.mjs').write_text(s)
print('Prepared real-GPU revision harness; not executed')
