# Quiz GPU diagnostic results — 2 December 2026

The normal Quiz build and six no-model UI phases passed. Actual GPU Quiz
acceptance remains **failed**, separately from that normal acceptance.

All four attempts used the unchanged normal executable SHA256
`8908232aeebff5e4c4eca5bf79d4fcdbf0db6c64d42fe0646ca184fa7335255f`
and the existing pinned Qwen3.5-4B Q4_K_M model on RTX 5090. This is not a
GTX 1080 Ti test. Raw synthetic evidence and hashes are in
`evidence/quiz-gpu-20261202/index.json`; no vault, WebView profile or user data
is included.

1. **r1:** picker timed out before the host subsequently slept. The later sleep
   interrupted cleanup/reporting and exceeded the supervisor deadline. The
   picker failure must not be attributed to that later sleep. Owned processes
   were ultimately closed; neither generation nor model loading was proved.
2. **r2:** bounded picker diagnostics exposed an exact-title owned dialog but
   empty class names. A self-owned hidden STATIC window probe found that
   GetClassNameW rejected a 32768-character buffer with error 122, whereas
   32767, 512 and 256 succeeded. The probe window was destroyed. That probe was
   observed in terminal output only; the retained mocked regression tests and
   subsequent r3 actual class metadata provide reproducible follow-up evidence.
   A 512-character buffer and explicit read-error checks fixed this helper bug.
3. **r3:** actual class metadata identified an ownerless #32770 dialog in the
   freshly spawned app PID. Its filename Edit1148 was inside ComboBox1148 and
   ComboBoxEx32 1148. The helper stopped because it previously required a
   nonempty owner chain. Commit baa4ce89 admits only the observed owned layout;
   foreign owners, duplicates and unsupported controls still reject. Seventeen
   mocked tests passed; the application binary was unchanged.
4. **r4:** the actual owned picker succeeded and CUDA model loading resolved.
   The first English synthetic unit generated no accepted questions. The app
   returned `QUIZ: No accepted questions or question limit exceeded`; no
   questions or completed deck were published. The test stopped at that first
   unexpected failure. No German generation, scoring, cancellation or lock
   generation phase is accepted from this run. Raw generation and parser
   rejection reasons were not exposed, so the precise cause remains under
   diagnosis. Elapsed 58.14 seconds, zero owned processes after cleanup.

The temporary system-awake request was restored after the bounded r2–r4 jobs;
it neither changes the power plan nor prevents explicit manual sleep. Historical
installers and prior accepted normal UI artifacts remain unchanged.

## Manual testing

1. Review the normal build/fixture manifests in QUIZ_NATIVE_ACCEPTANCE_20261202.md
   and the four hash inventories here before running a new attempt.
2. Use the existing synthetic fixture and exact model path with the GPU
   supervisor, an explicit CUDA device, the pinned source/build-manifest hash,
   and a new output directory. Reserve the bounded model window first.
3. Confirm that only the fresh app's exact-title picker receives the pinned
   path. Unsupported/ambiguous/foreign dialogs must fail without interaction.
4. Inspect the load receipt separately from generation. A successful load is
   not proof that questions were valid or that all later cancellation/UI phases
   passed. Preserve any first failure and verify zero owned processes after
   cleanup before another run.
