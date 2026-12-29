#!/bin/sh
# Test the gem as installed, with the locked runtime and test dependencies.
set -eu
cd "$(dirname "$0")"
work=$(mktemp -d)
trap 'rm -rf -- "${work:?}"' EXIT
export GEM_HOME="$work" GEM_PATH="$work" PATH="$work/bin:$PATH"
BUNDLE_FROZEN=true BUNDLE_PATH__SYSTEM=true bundle install
gem install --local --no-document "$1"
installed=$(ruby -rgraaf -e '
  gem = Gem.loaded_specs.fetch("graaf-lang")
  abort "Unexpected gem authors" unless gem.authors == ["Timon Vonk", "Bosun.ai"]
  puts gem.full_gem_path
')
sh ../../scripts/check-quickstart.sh ruby
rbs -I "$installed/sig" validate
RBS_TEST_TARGET='Graaf::*' RBS_TEST_OPT="-I$installed/sig" RBS_TEST_LOGLEVEL=error \
    RBS_TEST_RAISE=true ruby -rrbs/test/setup test/test_graaf.rb
test "$(ruby example.rb)" = "$(printf 'start -> ship\nproven')"
