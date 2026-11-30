# WiseMann

A free, open-source assistant that answers questions from your own documents, with every answer cited, and nothing leaving your machine or your company network. Part of the [CraftMann](https://www.craftmann.app/) family. Apache-2.0.

**Status:** pre-0.1, milestone M0 (skeleton). macOS 14+ on Apple Silicon.

Everything the app can do, the command line and AI agents can do too:

```sh
wisemann status                 # is WiseMann running, and may other apps use it?
wisemann system info --json
wisemann agent-reference        # Markdown list of every command and MCP tool
```

Other apps and the CLI are **off by default**. Turn them on in Settings › Agents & CLI.

See `specs/` for the product vision, the MVP spec and the agent interface, and `CLAUDE.md` for how the repo is organised.
