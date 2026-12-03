# Design brief: the in-app document viewer (0.2)

Audience: whoever designs this screen (Claude Design, or a person). Follow `design/DESIGN.md` and
`design/CLAUDE.design.md`: tokens and `wm-*` classes only, light and dark, every string in English and Vietnamese,
keyboard and VoiceOver complete. Technical findings are in `viewer-spike.md`.

## What it is

Clicking a citation number in an answer, or a source card in the Sources panel, opens the cited file inside the
app, at the cited page, with the cited passage highlighted. It replaces "open in the default app" as the main
action; "Open in default app" stays as a secondary action.

## Where it sits

An open question for the design: (a) a large overlay over the Ask screen, (b) a third tab in the right-hand panel
(too narrow for a page), or (c) the right panel widens into a viewer. Recommend (c) or (a). The answer stays visible
and the citation chip that opened it stays marked, so the user can step through the answer's citations.

## Content

- A header: file name, page or slide or section label ("Page 4 of 12"), the collection.
- The page, centred, scrollable and zoomable. The cited passage is highlighted (yellow-ish `--wm-` highlight token,
  readable in dark mode) and scrolled into view; if the passage spans lines or two blocks, all of it is highlighted.
- Previous and next page, zoom in and out and fit width, "Back to answer" (also Esc), "Open in default app".
- Several citations in one answer: next and previous citation (a small counter, "2 of 3"), so a user can check each
  claim without going back.

## States to design

1. Loading (PDF pages render in a moment).
2. PDF with text: highlighted passage.
3. Scanned PDF or image: page shown, no highlight, a short note ("This page is a picture; the passage cannot be
   marked yet").
4. Non-PDF (Word, Excel, PowerPoint, email, HTML, Markdown, text): the parsed text in the same frame with the passage
   highlighted and a location label (slide 3, sheet "Q2", section).
5. File changed or missing since it was indexed (the Sources panel already has this message; reuse it).
6. Very large file or a render error: message and "Open in default app".

## Accessibility

VoiceOver reads the file name, the page, and the highlighted passage text; the highlight is announced (not colour
alone). All controls reachable by keyboard; Esc closes; focus returns to the citation that opened it.

## Out of scope

Editing, annotation, search inside the viewer, thumbnails, printing.
