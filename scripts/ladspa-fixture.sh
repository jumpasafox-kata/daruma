#!/bin/sh
# Build the test LADSPA effect for `cargo test` in native/.
#   sh scripts/ladspa-fixture.sh [output]
# Then run the test with DARUMA_LADSPA_FIXTURE=<output>.
set -eu
out="${1:-/tmp/libdaruma-test-ladspa.so}"
case "$(uname -s)" in
  Darwin) cc -dynamiclib -o "$out" native/tests/fixtures/daruma-test-ladspa.c ;;
  MINGW*|MSYS*|CYGWIN*) cc -shared -o "${out%.so}.dll" native/tests/fixtures/daruma-test-ladspa.c ;;
  *) cc -shared -fPIC -o "$out" native/tests/fixtures/daruma-test-ladspa.c ;;
esac
echo "$out"
