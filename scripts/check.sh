#!/bin/sh
# --dev [FILTER] for quick iteration, --full for 2,000 random seeds and the RPM.
set -eu
cd "$(dirname "$0")/.."
exec python3 scripts/check.py "$@"
