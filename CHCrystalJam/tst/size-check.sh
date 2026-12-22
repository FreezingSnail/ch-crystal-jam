#!/bin/sh
# Size gate for CHCrystalJam.
#
# Two modes:
#   Measure an ELF and a .bin with riscv-none-embed-size:
#     size-check.sh --tool SIZE_TOOL --elf ELF --bin BIN
#   Check explicit boundary values without artifacts:
#     size-check.sh --bin-bytes N --static-ram N
#
# Limits default to FLASH_MAX=50944, RAM_MAX=18416, BIN_MAX=50432.
# Override with --flash-max, --ram-max, --bin-max.
# Exit 0 on pass, non-zero on gate failure or missing inputs.

flash_max=50944
ram_max=18416
bin_max=50432
tool=
elf=
bin=
bin_bytes=
static_ram=
mode=

die() {
	printf 'size-check: %s\n' "$1" >&2
	exit 2
}

usage() {
	printf 'usage: %s (--tool TOOL --elf ELF --bin BIN | --bin-bytes N --static-ram N) [--flash-max N] [--ram-max N] [--bin-max N]\n' "$0" >&2
	exit 2
}

while [ $# -gt 0 ]; do
	case "$1" in
		--tool)      [ $# -ge 2 ] || usage; tool=$2; shift 2 ;;
		--elf)       [ $# -ge 2 ] || usage; elf=$2; shift 2 ;;
		--bin)       [ $# -ge 2 ] || usage; bin=$2; shift 2 ;;
		--bin-bytes) [ $# -ge 2 ] || usage; bin_bytes=$2; mode=values; shift 2 ;;
		--static-ram) [ $# -ge 2 ] || usage; static_ram=$2; mode=values; shift 2 ;;
		--flash-max) [ $# -ge 2 ] || usage; flash_max=$2; shift 2 ;;
		--ram-max)   [ $# -ge 2 ] || usage; ram_max=$2; shift 2 ;;
		--bin-max)   [ $# -ge 2 ] || usage; bin_max=$2; shift 2 ;;
		-h|--help)   usage ;;
		*)           die "unknown argument: $1" ;;
	esac
done

is_uint() {
	case "$1" in
		''|*[!0-9]*) return 1 ;;
		*) return 0 ;;
	esac
}

is_uint "$flash_max" || die "flash limit must be a non-negative integer: $flash_max"
is_uint "$ram_max"   || die "ram limit must be a non-negative integer: $ram_max"
is_uint "$bin_max"   || die "bin limit must be a non-negative integer: $bin_max"

if [ "$mode" = values ]; then
	[ -n "$bin_bytes" ] && [ -n "$static_ram" ] || usage
	is_uint "$bin_bytes"  || die "bin bytes must be a non-negative integer: $bin_bytes"
	is_uint "$static_ram" || die "static RAM must be a non-negative integer: $static_ram"
	flash=0
	ram=$static_ram
	has_flash=0
else
	[ -n "$tool" ] || die "missing measurement tool: --tool SIZE_TOOL (riscv-none-embed-size not found; set SIZE_TOOL)"
	[ -n "$elf" ]  || die "missing ELF artifact: --elf ELF is required"
	[ -n "$bin" ]  || die "missing binary artifact: --bin BIN is required"
	[ -x "$tool" ] || die "measurement tool not found or not executable: $tool (set SIZE_TOOL)"
	[ -f "$elf" ] && [ -r "$elf" ] || die "ELF not found or not readable: $elf (run make build or set ELF/DIST_DIR)"
	[ -f "$bin" ] && [ -r "$bin" ] || die "BIN not found or not readable: $bin (run make build or set BIN/DIST_DIR)"

	size_out=$("$tool" -A "$elf") || die "measurement tool failed on ELF: $elf"
	values=$(printf '%s\n' "$size_out" | awk '
		$1 == ".text" && $2 ~ /^[0-9]+$/ { t = $2; ft = 1 }
		$1 == ".data" && $2 ~ /^[0-9]+$/ { d = $2; fd = 1 }
		$1 == ".bss"  && $2 ~ /^[0-9]+$/ { b = $2; fb = 1 }
		END {
			if (!ft || !fd || !fb) exit 1;
			printf "%d %d %d\n", t, d, b;
		}') || die "could not parse size output for ELF: $elf (need numeric .text, .data and .bss sections)"
	set -- $values
	[ $# -eq 3 ] || die "could not parse size output for ELF: $elf"
	text=$1; data=$2; bss=$3
	flash=$((text + data))
	ram=$((data + bss))
	bin_bytes=$(wc -c < "$bin" | tr -d ' ')
	has_flash=1
fi

status=0
msg=
if [ "$has_flash" -eq 1 ]; then
	printf 'size: flash=%d/%d (%d free) [informational]\n' \
		"$flash" "$flash_max" "$((flash_max - flash))"
fi

printf 'size: ram=%d/%d (%d free)\n' \
	"$ram" "$ram_max" "$((ram_max - ram))"

if [ "$bin_bytes" -le 50432 ]; then pages='two pages';
elif [ "$bin_bytes" -le 50688 ]; then pages='one page (no power-loss redundancy)';
else pages='unavailable'; fi
printf 'size: binary extent=%d/%d (%d free); saving: %s\n' \
	"$bin_bytes" "$bin_max" "$((bin_max - bin_bytes))" "$pages"

if [ "$bin_bytes" -gt "$bin_max" ]; then
	msg="${msg:+$msg; }binary extent $bin_bytes exceeds limit $bin_max by $((bin_bytes - bin_max))"
fi
if [ "$ram" -gt "$ram_max" ]; then
	msg="${msg:+$msg; }static RAM $ram exceeds limit $ram_max by $((ram - ram_max))"
fi

if [ "$status" -eq 0 ] && [ -n "$msg" ]; then
	printf 'size: FAIL: %s\n' "$msg" >&2
	exit 1
fi

printf 'size: PASS: binary %d below %d (%d free), static RAM %d below %d (%d free)\n' \
	"$bin_bytes" "$bin_max" "$((bin_max - bin_bytes))" \
	"$ram" "$ram_max" "$((ram_max - ram))"
exit 0
