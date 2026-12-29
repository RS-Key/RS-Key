# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors

set -euo pipefail

tests=$(realpath "${1:?expected an OCI archive}")
for transport in usbip usbredir; do
  echo "::group::Smoke $transport"
  time python -I "$(dirname "${BASH_SOURCE[0]}")/usb_check.py" "$transport" "$tests"
  echo "::endgroup::"
done
