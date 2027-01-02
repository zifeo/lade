# Static musl `lade` on alpine; ca-certificates is required for TLS to vault backends.

FROM alpine:3 AS fetch
ARG VERSION
ARG TARGETARCH
RUN apk add --no-cache curl tar coreutils
# GitHub can answer 404 for a few seconds on an asset it just listed.
# § one tp05szjjy.a@wcjjn, tp05szjjy.b@mza87
RUN set -eu; \
  case "$TARGETARCH" in \
  amd64) TARGET=x86_64-unknown-linux-musl ;; \
  arm64) TARGET=aarch64-unknown-linux-musl ;; \
  *) echo "unsupported architecture: $TARGETARCH" >&2; exit 1 ;; \
  esac; \
  base="https://github.com/zifeo/lade/releases/download/v${VERSION}"; \
  asset="lade-v${VERSION}-${TARGET}.tar.gz"; \
  retry="--retry 6 --retry-delay 10 --retry-all-errors"; \
  curl -fsSL $retry "${base}/${asset}" -o /tmp/lade.tar.gz; \
  curl -fsSL $retry "${base}/${asset}.sha256" -o /tmp/lade.sha256; \
  echo "$(cut -d' ' -f1 /tmp/lade.sha256)  /tmp/lade.tar.gz" | sha256sum -c -; \
  tar -xzf /tmp/lade.tar.gz -C /usr/local/bin; \
  chmod +x /usr/local/bin/lade; \
  if [ -f /usr/local/bin/age-plugin-lade ]; then chmod +x /usr/local/bin/age-plugin-lade; fi

FROM alpine:3
RUN apk add --no-cache ca-certificates
COPY --from=fetch /usr/local/bin/ /usr/local/bin/
ENTRYPOINT ["/usr/local/bin/lade"]
