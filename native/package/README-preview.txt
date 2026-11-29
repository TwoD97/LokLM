LokLM Native Preview — local Windows CUDA package

Open loklm-native.exe from this folder. Keep the DLLs beside it.
This preview uses its separate native application identity and does not replace
the original Electron LokLM installation. Choose a copy of your workspace for
testing; migration of every older vault format is not yet accepted.

Requirements
- Windows x64 and an installed Microsoft Edge WebView2 runtime.
- For model execution: an NVIDIA driver compatible with CUDA 13.3.
- This specific build contains sm_120a kernels and was tested on an RTX 5090.
  It is NOT a GTX 1080 Ti build or a general NVIDIA compatibility release.
- Model files are supplied separately. This package downloads no models.

CUDA and Visual C++ runtime DLLs are included for local testing, so CUDA Toolkit
does not need to be on PATH. Windows, WebView2 and the NVIDIA driver are system
prerequisites; they are not copied into this folder. There is no CPU fallback.
Do not start a model while Macro's training/evaluation owns the GPU.

Accepted application behavior includes encrypted library/history/settings,
document refresh and replacement, retiring stale citations, GPU indexing,
retrieval/reranking and checked answers on the recorded synthetic fixtures.
Package-level acceptance is recorded separately in package-report.json and
the release evidence. Copying a tested EXE does not test an installer.

This is an unsigned LOCAL PREVIEW, not a completed replacement for all original
LokLM features. Mistral integration, broader feature parity, clean-host setup,
installer/update/uninstall acceptance and UI performance comparison remain open.
The dependency inventory retains unresolved notice entries. Do not redistribute
this candidate as a public release until the distribution review is completed.

Third-party terms
See licenses/ and licenses/dependencies/manifest.json for collected notices.
NVIDIA: https://docs.nvidia.com/cuda/eula/index.html
Microsoft runtime: https://learn.microsoft.com/en-us/cpp/windows/redistributing-visual-cpp-files
Microsoft distributable list: https://aka.ms/vs/17/redist.txt

Preservation
The package does not install, migrate, delete, or update anything when staged.
The application writes its own preview data when you run it. Keep your original
vault and backup intact. Deleting this package folder is not an uninstall of
application data. This preview contains no automatic update mechanism.
