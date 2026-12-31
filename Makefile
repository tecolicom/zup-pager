# Build, test and install the commands of this repository.
#
#   make              build the commands (release)
#   make test         run the tests
#   make check        run the tests, clippy and rustfmt --check
#   make install      install the commands into $(PREFIX)/bin
#   make uninstall    remove them
#   make bench FILE=x compare the speed with the Perl version
#   make compare      compare the outputs with the Perl version
#   make man          make docs/zup.1 of docs/zup.1.md (by pandoc)
#   make licenses     make THIRD-PARTY-LICENSES (by cargo-about)
#   make clean        remove the build

CARGO  ?= cargo
PREFIX ?= $(HOME)/.cargo
BINS    = ansitext-tools zup-pager

.PHONY: all build test check install uninstall bench compare man licenses clean

all: build

build:
	$(CARGO) build --release --workspace

test:
	$(CARGO) test --workspace

check: test
	$(CARGO) clippy --workspace --all-targets --all-features -- -D warnings
	$(CARGO) fmt --all --check

install:
	for b in $(BINS); do $(CARGO) install --locked --path bins/$$b --root $(PREFIX) || exit; done

uninstall:
	for b in $(BINS); do $(CARGO) uninstall --root $(PREFIX) $$b || exit; done

bench:
	@test -n "$(FILE)" || { echo "usage: make bench FILE=file" >&2; exit 2; }
	./bench.sh $(FILE)

compare:
	./compare.sh

man:
	pandoc -f markdown-smart -s -t man docs/zup.1.md -o docs/zup.1

licenses:
	$(CARGO) about generate --locked --fail -m bins/zup-pager/Cargo.toml -o THIRD-PARTY-LICENSES about.hbs

clean:
	$(CARGO) clean
