#!/bin/sh
# The manual's live preview at http://127.0.0.1:8000/fabelica/ (rebuilt on every change); the first
# time it makes .venv with MkDocs (requirements-docs.txt).
set -eu
cd "$(dirname "$0")/.."
[ -x .venv/bin/mkdocs ] || { python3 -m venv .venv && .venv/bin/pip install -q -r requirements-docs.txt; }
exec .venv/bin/mkdocs serve "$@"
