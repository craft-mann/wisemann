# WiseMann — Product vision

Version 0.1 · 30 Nov 2026 · Owner: Trung Tran · Source: https://claude.ai/artifact/5uMV7h61zYrRw7pvPyctAL

> Read this for the *why*. For anything about *what to build and how*, `02-mvp-functional-technical-spec.md` wins. The original vision doc's architecture table and roadmap were written before the MVP spec and are left out here on purpose.

## What it is

**WiseMann** is a free, open-source desktop assistant from the [CraftMann](https://www.craftmann.app/) studio. It answers questions from your own documents, cites every answer, and nothing leaves your computer. Its mascot is a friendly owl.

## The problem

Local model runners like LM Studio and Ollama run models well, but their document support is per chat: no persistent knowledge base, no folder watching, nothing a non-technical person can set up in minutes. Cloud assistants solve that but are off-limits for confidential data.

## Who it's for

Non-technical people in back offices (finance, HR, legal assistants, operations, admin) who work with piles of confidential documents. They should feel welcome, never tested.

| User | Typical question | Why local matters |
| --- | --- | --- |
| Legal assistant, paralegal | "Which of our contracts have an uncapped liability clause?" | Client confidentiality |
| HR officer | "How many days of parental leave do employees get?" | Personal employee data |
| Accountant, finance clerk | "List invoices over $10k without a matching PO." | Client financial data |
| Operations, admin | "What did the board decide about the 2027 budget?" | Internal, unpublished records |
| Clinic or office administrator | "Summarise this patient's referral letters from 2025." | Patient data rules (HIPAA, GDPR) |

**Out of scope:** consumer chat, image generation, model training and fine-tuning.

## Positioning

LM Studio is a model runner for enthusiasts. WiseMann is a private, friendly knowledge assistant for people who just want answers from their files. It can use LM Studio, Ollama or its own built-in engine underneath.

## Principles

1. **Friendly first.** Warm colours, round shapes, big readable text, plain words. Anyone should know what to do within five seconds of any screen.
2. **Cited or silent.** Every answer links to the passage it came from, or says "Not found in your documents".
3. **Local and private.** Works fully offline after one model download. No account, no telemetry.
4. **No knobs by default.** The app picks models for the hardware; technical settings stay in AI models and Settings.
5. **One app.** A single signed Rust app; no Python, no Docker.
6. **AI-native.** Everything the app can do, the CLI and an MCP server can do too, through one action layer. Agent access is off until the user turns it on (`04-agent-interface.md`).

## Open source and money

- **Licence:** Apache-2.0 for the whole app, like the rest of CraftMann.
- **No business model.** WiseMann stays free and local: no paid tier, no hosted service, no accounts. Funding, if ever needed, comes from sponsorship only and never by gating a feature.

## Success metrics for the first 6 months

- Time from install to first cited answer: under 10 minutes on a 16 GB Mac.
- Answer quality tracked on a public evaluation set every release (targets in the MVP spec, NFR-QUAL).
- 10 interviews with back-office users before the MVP is frozen.
- 5 external contributors.

## Risks

| Risk | Mitigation |
| --- | --- |
| Small local models give wrong answers | Strict citation mode, reranking, and "not found" when retrieval finds nothing relevant |
| LM Studio or Ollama add persistent RAG | Stay focused on friendliness, citations and back-office workflows; WiseMann can still use them as engines |
| Document parsing quality (scans, tables) | Clear per-file status; OCR in v1 |
| Non-technical users stuck on model setup | Automatic hardware check and one recommended model; plain-language errors |
| Maintainer burnout | Small core, clear crate boundaries |

## After the MVP (not committed)

- v1: OCR, cloud-folder connectors that copy into the local index, job templates (contract review, invoice check), local OpenAI-compatible API, encrypted index.
- v2: community template gallery, more file types, Windows build.
