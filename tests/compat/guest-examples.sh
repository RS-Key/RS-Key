# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors

# Each archive is built from its standalone Dockerfile in the CI workspace.
set -euo pipefail

for client in hello c-fido python-fido pcsc otp upgrade; do
  echo "::group::USB client $client"
  time python -I "$(dirname "${BASH_SOURCE[0]}")/usb_check.py" --docker-archive "$client.tar"
  echo "::endgroup::"
done

time python -I -m pytest -v sdk --rskey-backend=both --basetemp="$PWD/runs/sdk-pytest"
