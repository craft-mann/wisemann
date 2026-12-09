# OCR spike: Apple Vision on degraded text (release plan 0.2.3, A2)

Date: 9 Dec 2026. Machine: M4 Pro, macOS 26. Script: `tests/manual/ocr-spike/run.sh` (Swift, no dependencies, no real documents).

## What was measured

Ten invented paragraphs per language (English, Vietnamese with full diacritics; 60 to 75 words each, with numbers and dates) were drawn in four fonts, then degraded the way a scan or a phone photo is, in 12 steps. Vision ran with `VNRecognizeTextRequest`, accurate level, language correction off, once with automatic language detection and once with the language named. Error rates are Levenshtein distance over characters after Unicode normalisation (CER), the same with accents removed, and over words (WER).

| Step | English CER | Vietnamese CER |
| --- | --- | --- |
| clean, 14 pt at 150 dpi | 0.0% | 0.0% |
| small print (10 pt) | 0.0% | 0.0% |
| skew 2 degrees | 0.0% | 0.0% |
| skew 5 degrees and blur | 0.0% | 0.0% |
| low resolution (75 dpi, then 52 dpi) | 0.0% | 0.4% |
| noisy scan, reduced contrast | 1.5% | 3.1% |
| phone photo (3 degrees, uneven light, blur, JPEG 40) | 0.0% | 0.0% |
| harsh photo (4 degrees, shadow, blur, 60% size, JPEG 30) | 0.8% | 3.0% |
| faded copy (contrast 45%, blur, noise) | 11.4% | 13.1% |
| small print at 75 dpi | 0.0% | 1.3% |
| small print, phone photo | 0.0% | 0.8% |

Summary over the 12 steps: English mean 1.1% (median 0.0%), Vietnamese mean 1.8% (median 0.4%). Vietnamese with accents ignored: 1.0%, so about 0.8 points of the Vietnamese error is wrong or missing tone marks. Naming the language changed nothing measurable.

## What this does not show

- The text is rendered type, one column, on a plain page. It is a floor, not a forecast. Real scans add halftone, bleed-through, stamps, tables, columns, handwriting and stains, none of which are tested here.
- One step of my first run (a noise filter at the wrong scale) produced an image a person could not read either; it scored 85 to 100% and was replaced, not averaged in. The faded copy at 11 to 13% is the real weak spot: low contrast, not resolution.
- Twelve steps per language, one paragraph each: the differences between steps under about 1 point are noise.

## Reading

On this material Vision is good enough for retrieval in both languages (WER 5% and 7%). The open risk is real Vietnamese scans, which this test cannot measure. Scans from the owner (deleted afterwards, only rates reported) would close it; without them the release notes say the Vietnamese rate on real scans is not measured.
