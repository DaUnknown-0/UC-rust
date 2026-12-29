#!/bin/bash
# cargo.sh <cargo arguments>: cargo without the folders of this computer in the result. Texts of a panic name the source file, for a crate
# from the registry with its full path, and with it the name of the user. Every build that may be published goes through here.
H="$(cygpath -m "${CARGO_HOME:-$HOME/.cargo}" 2>/dev/null || echo "${CARGO_HOME:-$HOME/.cargo}")"; P="$(cygpath -m "$PWD" 2>/dev/null || pwd)"
# low priority: the user may be playing. Behind the subcommand: with a --config of the caller there as well, one in front of it would not count.
C=$1; shift
exec nice -n 10 cargo "$C" --config "target.i686-pc-windows-msvc.rustflags=['--remap-path-prefix=${H//\//\\}=cargo','--remap-path-prefix=${P//\//\\}=src']" "$@"
