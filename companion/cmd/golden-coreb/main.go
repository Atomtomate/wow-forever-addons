// Command golden-coreb writes the golden vectors the Rust port of the companion's core
// (companion-app/core, "core port B") is tested against. The vectors are the output of the Go
// packages savedvars, dataaddon, install and gamefind; the Rust tests reproduce every file byte
// for byte. Run it through `make golden-coreb`; `go test ./...` fails when the committed files
// are stale (main_test.go).
//
// Canonical form of a value, compact JSON ending in LF, written by hand here and in the Rust
// test helper so that neither depends on a JSON library's float or string formatting:
//
//	strings   bytes 0x20-0x7e literal, except `"` and `\` (escaped); every other byte \u00XX
//	nil       ["nil"]         bool  ["b",true]       string  ["s","..."]
//	table     ["t",[[K,V],...]] in source order
//	number    ["i",N] when integral, |N| < 2^53 and not -0; otherwise ["f","<16 hex digits of the bits>"]
//
// Once the Go program is removed (piece 5 of docs/HANDOFF.md) the vectors stay as frozen
// fixtures and this generator and its staleness test go with it.
package main

import (
	"flag"
	"fmt"
	"math"
	"os"
	"path/filepath"
	"sort"
	"strings"
)

// files maps a slash-separated path under the output folder to its content.
type files map[string][]byte

func (f files) put(path string, data []byte) { f[path] = data }

// group numbers the cases of one folder: NNN-name.
type group struct {
	prefix string
	n      int
}

func newGroup(prefix string) *group { return &group{prefix: prefix} }

// next returns the path stem NNN-name of the next case.
func (g *group) next(name string) string {
	g.n++
	return fmt.Sprintf("%s/%03d-%s", g.prefix, g.n, name)
}

// qs is the canonical string: lossless for bytes.
func qs(s string) string {
	var b strings.Builder
	b.WriteByte('"')
	for i := 0; i < len(s); i++ {
		c := s[i]
		switch {
		case c == '"' || c == '\\':
			b.WriteByte('\\')
			b.WriteByte(c)
		case c < 0x20 || c > 0x7e:
			fmt.Fprintf(&b, "\\u%04x", c)
		default:
			b.WriteByte(c)
		}
	}
	b.WriteByte('"')
	return b.String()
}

// num is the canonical number, see the package comment.
func num(f float64) string {
	if f == math.Trunc(f) && math.Abs(f) < 1<<53 && !(f == 0 && math.Signbit(f)) {
		return fmt.Sprintf(`["i",%d]`, int64(f))
	}
	return fmt.Sprintf(`["f","%016x"]`, math.Float64bits(f))
}

// generate builds every vector. root is the repository root, for the one sample file that is
// kept in the Go package's testdata.
func generate(root string) (files, error) {
	out := files{}
	if err := genParse(out, root); err != nil {
		return nil, err
	}
	if err := genRead(out); err != nil {
		return nil, err
	}
	if err := genDataaddon(out); err != nil {
		return nil, err
	}
	if err := genInstall(out); err != nil {
		return nil, err
	}
	genGamefind(out)
	return out, nil
}

func main() {
	dir := flag.String("out", "", "folder to write the vectors into (created if missing)")
	root := flag.String("root", ".", "repository root")
	flag.Parse()
	if *dir == "" {
		fmt.Fprintln(os.Stderr, "golden-coreb: -out is required")
		os.Exit(2)
	}
	out, err := generate(*root)
	if err != nil {
		fmt.Fprintln(os.Stderr, "golden-coreb:", err)
		os.Exit(1)
	}
	var names []string
	for p := range out {
		names = append(names, p)
	}
	sort.Strings(names)
	for _, p := range names {
		full := filepath.Join(*dir, filepath.FromSlash(p))
		if err := os.MkdirAll(filepath.Dir(full), 0o755); err != nil {
			fmt.Fprintln(os.Stderr, "golden-coreb:", err)
			os.Exit(1)
		}
		if err := os.WriteFile(full, out[p], 0o644); err != nil {
			fmt.Fprintln(os.Stderr, "golden-coreb:", err)
			os.Exit(1)
		}
	}
	fmt.Printf("golden-coreb: wrote %d files to %s\n", len(out), *dir)
}
