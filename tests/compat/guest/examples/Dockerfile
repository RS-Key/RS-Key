# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors

FROM alpine:3.22@sha256:49340b346798875b5592e5d420241f2f9cfba5f47e62ebb1446a1b34734e898f AS hello
COPY hello/test.sh /
ENTRYPOINT ["/bin/sh", "/test.sh"]

FROM python:3.13-slim@sha256:8ecf205d1da0963036b80808e1d91b2a92c6eb305ecf9e663b5b4934e33d0f1f AS python-base

FROM python-base AS otp
COPY otp/status.py /
ENTRYPOINT ["python", "/status.py"]

FROM python-base AS fido
COPY requirements.txt /
RUN python -m pip install --no-cache-dir --disable-pip-version-check --only-binary=:all: --require-hashes -r /requirements.txt
USER 1000:1000
ENTRYPOINT ["python", "/check.py"]

FROM fido AS python-fido
COPY --chmod=0644 python-fido/check.py /

FROM fido AS sdk
COPY sdk/check.py sdk/verify.py /

FROM fido AS upgrade
COPY upgrade/check.py /

FROM debian:bookworm-slim@sha256:8fc23199a66929a35c183c2592c022cd5a99f07fd512fc0e1b9cee4b7329fe2c AS bookworm
COPY --from=python-base /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/
# A frozen security index expires after a week. Pin its signed bytes as well
# as the timestamp and keep APT signature checks for both archives.
RUN set -eu; \
    rm /etc/apt/sources.list.d/debian.sources; \
    echo 'deb https://snapshot.debian.org/archive/debian/20261230T000000Z/ bookworm main' >/etc/apt/sources.list; \
    echo 'deb [check-valid-until=no] https://snapshot.debian.org/archive/debian-security/20261230T000000Z/ bookworm-security main' >>/etc/apt/sources.list; \
    apt-get update --error-on=any; \
    cd /var/lib/apt/lists; \
    printf '77737fa4b34f2693e982cc9ee35736816c35a7778fc2d326cc1bbf5b301fe1aa  %s\n' *_bookworm_InRelease | sha256sum -c -; \
    printf 'c56602aad8083b9e39f59ca67a9dd6ca7cf11f06509a9526c35c3b3faeb30aa2  %s\n' *_bookworm-security_InRelease | sha256sum -c -

FROM bookworm AS pcsc
RUN apt-get install -y --no-install-recommends python3-pyscard libpcsclite1
COPY pcsc/select_card.py /
ENTRYPOINT ["python3", "/select_card.py"]

FROM bookworm AS c-fido
RUN apt-get install -y --no-install-recommends gcc libc6-dev libfido2-dev
COPY c-fido/main.c /
RUN cc -Wall -Werror main.c -lfido2 -o /check
USER 1000:1000
ENTRYPOINT ["/check"]
