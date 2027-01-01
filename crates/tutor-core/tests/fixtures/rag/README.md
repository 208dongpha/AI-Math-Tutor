# Synthetic M6 RAG fixtures

These small synthetic files contain no personal study material. They are
committed so reader tests and independent reviewers can reproduce M6 T2
behavior deterministically.

- `page_gap.pdf` — three-page text PDF: page 1 says
  `Page one: derivative definition.`, page 2 is blank, page 3 says
  `Page three: power rule.`.
- `graphics_only.pdf` — one page with only a filled vector shape and no text
  (stands in for a scanned/image-only PDF that must be rejected as no text).
- `encrypted.pdf` — the same three-page text PDF encrypted with Ghostscript
  (`-sOwnerPassword=owner -sUserPassword=secret -dEncryptionR=3 -dKeyLength=128`).

They were generated with Ghostscript 10 using `-sDEVICE=pdfwrite` from
PostScript sources under `/tmp`; the generated PDF bytes are fixture data only.
Per-page extraction fidelity with the pinned `pdf-extract` crate version is
recorded in `docs/modules/M6/evidence/t2-pdf-fidelity.txt`.
