#!/bin/sh
# Cargo runner (see ../.cargo/config.toml): sign the debug app binary, then run it.
#
# macOS ties privacy permissions (notifications, files, camera, ...) to the code
# signature. The linker's ad-hoc signature changes with every build, so macOS
# asks again after each rebuild. A local self-signed certificate keeps it stable.
#
# Identity: $APPLE_SIGNING_IDENTITY if set ("-" keeps the ad-hoc signature), else
# the "Nonla Desk Local" certificate if the keychain has it, else none.
bin="$1"
case "$(basename "$bin")" in
nonla-desk)
  id="${APPLE_SIGNING_IDENTITY:-}"
  if [ -z "$id" ] && security find-identity -p codesigning 2>/dev/null | grep -q '"Nonla Desk Local"'; then
    id="Nonla Desk Local"
  fi
  if [ -n "$id" ] && [ "$id" != "-" ]; then
    codesign --force --sign "$id" --identifier com.devnonla.nonla-desk.dev "$bin" 2>/dev/null ||
      echo "run-signed: could not sign with $id, running unsigned" >&2
  fi
  ;;
esac
exec "$@"
