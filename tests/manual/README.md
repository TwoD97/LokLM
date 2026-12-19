<a id="manuelle-testszenarien"></a>

# Manual test scenarios

This directory contains the manual test scenarios (M list).

Under the convention in Appendix A, automated unit and integration tests live alongside their source modules as `*.test.ts` or `*.test.tsx` files.

Reserve this directory for instructions that a person follows step by step on a built, runnable version of the program.

Typical scenarios include the following.

- Register a new user for the first time.
- Log in and out.
- Reset access with a recovery code.
- Send a chat message and check the response.
- Click and verify sources and citations.
- Run smoke tests on different hardware.

## Format

Create a separate Markdown file for each scenario. Use the filename pattern `<NN>-<kurzer-name>.md`, where the second placeholder is a short name.
