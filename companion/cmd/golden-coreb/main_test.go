package main

import (
	"bytes"
	"io/fs"
	"os"
	"path/filepath"
	"runtime"
	"sort"
	"testing"
)

// The vectors under companion-app/core/tests/golden/coreb are what the Rust core is tested
// against. When a Go package changes, regenerate them with `make golden-coreb` and commit the
// result. Only on Linux: the path-style and symlink cases are Unix ones.
func TestCommittedVectorsAreCurrent(t *testing.T) {
	if runtime.GOOS != "linux" {
		t.Skip("the vectors are generated on Linux")
	}
	root := filepath.Join("..", "..", "..")
	dir := filepath.Join(root, "companion-app", "core", "tests", "golden", "coreb")
	want, err := generate(root)
	if err != nil {
		t.Fatal(err)
	}
	have := files{}
	err = filepath.WalkDir(dir, func(p string, d fs.DirEntry, err error) error {
		if err != nil || d.IsDir() || d.Name() == ".gitattributes" {
			return err
		}
		rel, _ := filepath.Rel(dir, p)
		b, err := os.ReadFile(p)
		have[filepath.ToSlash(rel)] = b
		return err
	})
	if err != nil {
		t.Fatal(err)
	}
	var names []string
	for p := range want {
		names = append(names, p)
	}
	for p := range have {
		if _, ok := want[p]; !ok {
			names = append(names, p)
		}
	}
	sort.Strings(names)
	stale := 0
	for _, p := range names {
		w, wok := want[p]
		h, hok := have[p]
		switch {
		case !hok:
			t.Errorf("missing: %s", p)
			stale++
		case !wok:
			t.Errorf("extra (not generated any more): %s", p)
			stale++
		case !bytes.Equal(w, h):
			t.Errorf("differs: %s", p)
			stale++
		}
	}
	if stale > 0 {
		t.Fatalf("%d vector files are stale: run `make golden-coreb` and commit the result", stale)
	}
}
