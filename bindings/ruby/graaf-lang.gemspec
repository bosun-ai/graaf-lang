# frozen_string_literal: true

require "json"

metadata = JSON.parse(IO.popen(%w[cargo metadata --locked --no-deps --format-version 1], &:read))
package = metadata.fetch("packages").find { |entry| entry["name"] == "graaf-packages" }

Gem::Specification.new do |spec|
  spec.name = "graaf-lang"
  spec.version = package.fetch("version")
  spec.authors = package.fetch("authors")
  spec.summary = package.fetch("description")
  spec.description = File.read(File.join(__dir__, "../../src/intro.md")).delete("*`").strip
  spec.homepage = package.fetch("repository")
  spec.license = package.fetch("license")
  spec.required_ruby_version = ">= 3.3"
  spec.metadata = {
    "source_code_uri" => "#{spec.homepage}/tree/main/bindings/ruby",
    "documentation_uri" => "#{spec.homepage}/blob/main/docs/bindings.md#ruby",
    "bug_tracker_uri" => "#{spec.homepage}/issues",
    "changelog_uri" => "#{spec.homepage}/blob/main/CHANGELOG.md",
    "allowed_push_host" => "https://rubygems.org"
  }
  spec.files = %w[LICENSE README.md lib/graaf/graaf.wasm] + Dir["lib/**/*.rb", "sig/**/*.rbs", "guides/*.md"]
  spec.extra_rdoc_files = ["README.md"]
  spec.add_dependency "wasmtime", "~> 50.0"
end
