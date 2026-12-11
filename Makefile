.RECIPEPREFIX = >
.PHONY: fmt fmt-check lint test build check clean

fmt:
> cargo fmt --all

fmt-check:
> cargo fmt --all -- --check

lint:
> cargo clippy --workspace --all-targets -- -D warnings

test:
> cargo test --workspace

check: fmt-check lint test

build:
> cargo build --release -p aurea-studio

clean:
> cargo clean
