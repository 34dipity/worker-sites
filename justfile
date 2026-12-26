default:
    @just --list

# Validate site definitions and list the registered workspaces.
catalog:
    cargo run --locked --quiet --manifest-path tools/Cargo.toml -- catalog

# Require empty plans across all registered workspaces.
check-live:
    cargo run --locked --quiet --manifest-path tools/Cargo.toml -- check-live

# Verify that a plan contains imports or unchanged resources.
plan workspace:
    cargo run --locked --quiet --manifest-path tools/Cargo.toml -- plan {{ quote(workspace) }}

# Record existing resources and verify an empty follow-up plan.
adopt workspace:
    cargo run --locked --quiet --manifest-path tools/Cargo.toml -- adopt {{ quote(workspace) }}

# Check formatting without remote credentials.
format-check:
    just --unstable --fmt --check
    terraform fmt -recursive -check
    cargo fmt --manifest-path tools/Cargo.toml --check
    taplo fmt --check --no-auto-config -- mise.toml repository.toml
    biome check --error-on-warnings tests/*.mts tests/tsconfig.json tests/package.json catalog account/policies.json tools/publish/package.json biome.json renovate.json

[private]
validate root workspace:
    TF_WORKSPACE={{ quote(workspace) }} terraform -chdir={{ quote(root) }} init -backend=false -input=false -lockfile=readonly
    TF_WORKSPACE={{ quote(workspace) }} terraform -chdir={{ quote(root) }} validate
    TF_WORKSPACE={{ quote(workspace) }} tflint --chdir={{ quote(root) }}

# Run the same tests and linters as pull requests.
check: format-check catalog (validate "modules/domain" "default") (validate "modules/publication" "default") (validate "sites" "worker-site-homepage") (validate "access" "worker-access-homepage") (validate "account" "worker-account-alerts")
    lefthook validate
    npm --prefix tests ci --ignore-scripts --no-audit --no-fund
    npm --prefix tools/publish ci --ignore-scripts --no-audit --no-fund
    node tools/publish/node_modules/wrangler/bin/wrangler.js --version
    cargo clippy --locked --manifest-path tools/Cargo.toml --all-targets -- -D warnings
    cargo test --locked --manifest-path tools/Cargo.toml
    tests/node_modules/.bin/tsc -p tests --pretty false
    node --test tests/*.test.mts
    arbitre --no-online
    zizmor --offline --persona pedantic --strict-collection --no-config -- .github/workflows
    gitleaks git --redact --no-banner
