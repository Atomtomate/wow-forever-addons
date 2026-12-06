package main

import (
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path"
	"path/filepath"
	"sort"
	"strings"
	"testing/fstest"

	"github.com/Atomtomate/wow-forever-addons/companion/internal/install"
)

func tocText(version string, files ...string) string {
	t := "## Interface: 16001\n## Version: " + version + "\n## OptionalDeps: ForeverFriendsData\n# comment\n"
	for _, f := range files {
		t += f + "\n"
	}
	return t
}

func genInstallToc(out files) {
	cases := []struct{ name, src string }{
		{"basic-crlf", "## Interface: 16001\r\n## Version: 0.1.0\r\n\r\nCore.lua\r\nsub\\Pack.lua\r\n"},
		{"lf", tocText("0.1.0", "Core.lua", "Lines.lua")},
		{"interface-list", "## Interface: 11508,11507\n## Version: 1\nCore.lua\n"},
		{"no-colon-and-extra-keys", "##Title\n## Notes: x\n## Version:1.0\n##Interface:2\n###Version: 9\nCore.lua\n"},
		{"key-case-matters", "## version: 1\n## interface: 2\nCore.lua\n"},
		{"spaces-around", "  ##   Version  :  1.2  \n\t## Interface:\t3\t\n\t Core.lua \t\n"},
		{"unicode-space-trimmed", "## Version: 1\n## Interface: 2\n Core.lua \n"},
		{"names-cleaned", "## Version: 1\n## Interface: 2\n./Core.lua\na//b.lua\na/./b/../c.lua\n.\\d\\e.lua\n"},
		{"comment-lines", "## Version: 1\n## Interface: 2\n# Core.lua\n#Other.lua\nReal.lua\n"},
		{"version-later-wins", "## Version: 1\n## Version: 2\n## Interface: 3\n"},
		{"no-files-is-fine", "## Version: 1\n## Interface: 2\n"},
		{"refused-dotdot", "## Version: 1\n## Interface: 2\n../x.lua\n"},
		{"refused-dotdot-only", "## Version: 1\n## Interface: 2\n..\n"},
		{"refused-dot-only", "## Version: 1\n## Interface: 2\n.\n"},
		{"refused-dot-slash", "## Version: 1\n## Interface: 2\n./\n"},
		{"refused-absolute", "## Version: 1\n## Interface: 2\n/abs.lua\n"},
		{"refused-backslash-absolute", "## Version: 1\n## Interface: 2\n\\abs.lua\n"},
		{"refused-drive", "## Version: 1\n## Interface: 2\nC:\\x.lua\n"},
		{"refused-colon-inside", "## Version: 1\n## Interface: 2\na:b.lua\n"},
		{"refused-climbs-out", "## Version: 1\n## Interface: 2\na/../../x.lua\n"},
		{"refused-after-good-lines", "## Version: 1\n## Interface: 2\nCore.lua\n../x\nMore.lua\n"},
		{"no-version", "## Interface: 1\nCore.lua\n"},
		{"no-interface", "## Version: 1\nCore.lua\n"},
		{"empty-version", "## Version:\n## Interface: 1\n"},
		{"empty", ""},
		{"files-only", "Core.lua\n"},
	}
	g := newGroup("install/toc")
	for _, c := range cases {
		stem := g.next(c.name)
		out.put(stem+".toc", []byte(c.src))
		t, err := install.ParseToc([]byte(c.src))
		var want string
		switch {
		case err == nil:
			var quoted []string
			for _, f := range t.Files {
				quoted = append(quoted, qs(f))
			}
			want = fmt.Sprintf(`{"version":%s,"interface":%s,"files":[%s]}`, qs(t.Version), qs(t.Interface), strings.Join(quoted, ","))
		case strings.Contains(err.Error(), "not allowed"):
			want = `{"error":"name"}`
		default:
			want = `{"error":"fields"}`
		}
		out.put(stem+".want", []byte(want+"\n"))
	}
}

func genInstallVersions(out files) {
	pairs := [][2]string{
		{"0.1.0", "0.1.0"}, {"0.1.0", "0.2"}, {"0.10.0", "0.9.9"}, {"1.0", "1.0.0"}, {"0.1.0-dev", "0.1.0"}, {"2", "10"},
		{"", ""}, {"", "0"}, {"x", "1"}, {"1.x", "1.0"}, {"1..2", "1.0.2"}, {"1.2.3.4", "1.2.3"}, {"1.2.3.4", "1.2.3.5"},
		{"007", "7"}, {"0.1.0", "0.01.0"}, {"-1", "0"}, {"+1", "0"}, {" 1", "1"},
		{"99999999999999999999", "99999999999999999998"}, {"99999999999999999999", "9223372036854775807"},
		{"9223372036854775806", "99999999999999999999"}, {"9223372036854775808", "1"}, {"1.99999999999999999999", "1.1"},
	}
	var b strings.Builder
	for _, p := range pairs {
		fmt.Fprintf(&b, "%s\t%s\t%d\n", p[0], p[1], install.CompareVersions(p[0], p[1]))
	}
	out.put("install/versions.want", []byte(b.String()))
}

func genClean(out files) {
	ins := []string{
		"", ".", "..", "/", "//", "/..", "/../..", "a", "a/", "a//b", "a/./b", "a/b/..", "a/b/../c", "a/..", "a/../..",
		"../a", "../../a", "/a/../..", "/a/b/", "a/.../b", "...", ".a", "a.", "./a", "././", "a/b/c/../../..", "a/b/c/../../../..",
		"/a/./b/../../c", "a b/c d", "é/ü/../ö", "x//", "//x", "./..", "../.", "a/./.", "/./a",
	}
	var b strings.Builder
	for _, in := range ins {
		fmt.Fprintf(&b, "%s\t%s\n", in, path.Clean(in))
	}
	out.put("install/clean.want", []byte(b.String()))
}

type stateEntry struct {
	Path    string `json:"path"`
	Content string `json:"content,omitempty"`
	Link    bool   `json:"link,omitempty"`
	Dir     bool   `json:"dir,omitempty"`
}

type stateSpec struct {
	Toc     string            `json:"toc"`
	Files   map[string]string `json:"files"`
	Before  []stateEntry      `json:"before"`
	Confirm *bool             `json:"confirm"`
}

// dumpTree lists the files and links below root as [path, content] sorted by path; a link is
// listed as "@link" and not followed.
func dumpTree(root string) string {
	var items []string
	_ = filepath.WalkDir(root, func(p string, d fs.DirEntry, err error) error {
		if err != nil || p == root {
			return err
		}
		rel, _ := filepath.Rel(root, p)
		rel = filepath.ToSlash(rel)
		switch {
		case d.Type()&fs.ModeSymlink != 0:
			items = append(items, fmt.Sprintf("[%s,%s]", qs(rel), qs("@link")))
		case d.IsDir():
		default:
			b, _ := os.ReadFile(p)
			items = append(items, fmt.Sprintf("[%s,%s]", qs(rel), qs(string(b))))
		}
		return nil
	})
	sort.Strings(items)
	return "[" + strings.Join(items, ",") + "]"
}

func genInstallState(out files) error {
	e := func(p, c string) stateEntry { return stateEntry{Path: p, Content: c} }
	installed := func(v string, files map[string]string, order ...string) []stateEntry {
		var es []stateEntry
		for _, n := range order {
			es = append(es, e("ForeverFriends/"+n, files[n]))
		}
		return append(es, e("ForeverFriends/ForeverFriends.toc", tocText(v, order...)))
	}
	yes, no := true, false
	mk := func(v string, files ...string) stateSpec {
		m := map[string]string{}
		for _, f := range files {
			m[f] = "new-" + f
		}
		return stateSpec{Toc: tocText(v, files...), Files: m}
	}
	with := func(s stateSpec, before []stateEntry, confirm *bool) stateSpec {
		s.Before, s.Confirm = before, confirm
		return s
	}
	oldFiles := map[string]string{"Core.lua": "old-Core.lua", "Pack.lua": "old-Pack.lua", "Old.lua": "x"}
	badToc := mk("0.1.0", "Core.lua")
	badToc.Toc = tocText("0.1.0", "../x.lua")
	noVersion := mk("0.1.0", "Core.lua")
	noVersion.Toc = "## Interface: 1\nCore.lua\n"
	failing := mk("0.2.0", "Core.lua", "Missing.lua")
	delete(failing.Files, "Missing.lua")
	missingFresh := mk("0.1.0", "Core.lua", "Missing.lua")
	delete(missingFresh.Files, "Missing.lua")

	cases := []struct {
		name string
		spec stateSpec
	}{
		{"fresh", mk("0.1.0", "Core.lua", "Pack.lua")},
		{"fresh-with-subfolder", mk("0.1.0", "Core.lua", "sub/Pack.lua")},
		{"empty-folder", with(mk("0.1.0", "Core.lua"), []stateEntry{{Path: "ForeverFriends", Dir: true}}, nil)},
		{"interrupted-first-install", with(mk("0.1.0", "Core.lua", "Pack.lua"),
			[]stateEntry{e("ForeverFriends/Core.lua", "half"), e("ForeverFriends/Pack.lua.tmp", "x")}, nil)},
		{"interrupted-by-base-name-of-subfolder-file", with(mk("0.1.0", "sub/Pack.lua"),
			[]stateEntry{e("ForeverFriends/Pack.lua", "stray")}, nil)},
		{"no-toc-with-foreign-file-no-confirm", with(mk("0.1.0", "Core.lua"),
			[]stateEntry{e("ForeverFriends/other.lua", "x")}, nil)},
		{"no-toc-with-subfolder-is-foreign", with(mk("0.1.0", "Core.lua"),
			[]stateEntry{e("ForeverFriends/sub/Core.lua", "x")}, nil)},
		{"foreign-declined", with(mk("0.1.0", "Core.lua"), []stateEntry{e("ForeverFriends/other.lua", "x")}, &no)},
		{"foreign-accepted", with(mk("0.1.0", "Core.lua"), []stateEntry{e("ForeverFriends/other.lua", "x"), e("ForeverFriends/mine.txt", "m")}, &yes)},
		{"older-replaced-stale-removed-others-kept", with(mk("0.2.0", "Core.lua"),
			append(installed("0.1.0", oldFiles, "Core.lua", "Old.lua"), e("ForeverFriends/notes.txt", "mine")), nil)},
		{"sweep-extensions", with(mk("0.2.0", "Core.lua"), append(installed("0.1.0", oldFiles, "Core.lua"),
			e("ForeverFriends/Old.XML", "x"), e("ForeverFriends/Old.TOC", "x"), e("ForeverFriends/.lua", "x"), e("ForeverFriends/Old.lua.bak", "x"),
			e("ForeverFriends/readme.md", "x"), e("ForeverFriends/data", "x"), e("ForeverFriends/cache/Deep.lua", "x")), nil)},
		{"same-version-current", with(mk("0.1.0", "Core.lua"), installed("0.1.0", map[string]string{"Core.lua": "new-Core.lua"}, "Core.lua"), nil)},
		{"same-version-repaired", with(mk("0.1.0", "Core.lua"), installed("0.1.0", map[string]string{"Core.lua": "edited"}, "Core.lua"), nil)},
		{"same-version-repaired-stale-file", with(mk("0.1.0", "Core.lua"),
			append(installed("0.1.0", map[string]string{"Core.lua": "new-Core.lua"}, "Core.lua"), e("ForeverFriends/Old.lua", "x")), nil)},
		{"same-version-tmp-leftover-kept", with(mk("0.1.0", "Core.lua"),
			append(installed("0.1.0", map[string]string{"Core.lua": "new-Core.lua"}, "Core.lua"), e("ForeverFriends/Core.lua.tmp", "x")), nil)},
		{"newer-left-alone", with(mk("0.1.0", "Core.lua"), installed("0.3.0", map[string]string{"Core.lua": "keep"}, "Core.lua"), nil)},
		{"newer-by-number-not-text", with(mk("0.9.0", "Core.lua"), installed("0.10.0", map[string]string{"Core.lua": "keep"}, "Core.lua"), nil)},
		{"old-toc-unparsable-is-older", with(mk("0.1.0", "Core.lua"),
			[]stateEntry{e("ForeverFriends/ForeverFriends.toc", "Core.lua\n"), e("ForeverFriends/Core.lua", "x")}, nil)},
		{"failed-update-keeps-old-toc", with(failing, installed("0.1.0", map[string]string{"Core.lua": "old"}, "Core.lua"), nil)},
		{"listed-file-missing-fresh", missingFresh},
		{"toc-refused", badToc},
		{"toc-without-version", noVersion},
		{"folder-is-a-file", with(mk("0.1.0", "Core.lua"), []stateEntry{e("ForeverFriends", "i am a file")}, nil)},
		{"link-left-alone", with(mk("0.1.0", "Core.lua"), []stateEntry{{Path: "ForeverFriends", Link: true}}, nil)},
		{"other-addons-untouched", with(mk("0.1.0", "Core.lua"), []stateEntry{e("Other/Core.lua", "o"), e("ForeverFriendsData/Data.lua", "d")}, nil)},
	}
	g := newGroup("install/state")
	for _, c := range cases {
		stem := g.next(c.name)
		spec, _ := json.MarshalIndent(c.spec, "", "  ")
		out.put(stem+"/spec.json", append(spec, '\n'))

		root, err := os.MkdirTemp("", "golden-install")
		if err != nil {
			return err
		}
		addons := filepath.Join(root, "addons")
		checkout := filepath.Join(root, "checkout")
		if err := os.MkdirAll(addons, 0o755); err != nil {
			return err
		}
		if err := os.MkdirAll(checkout, 0o755); err != nil {
			return err
		}
		if err := os.WriteFile(filepath.Join(checkout, "Core.lua"), []byte("dev"), 0o644); err != nil {
			return err
		}
		for _, en := range c.spec.Before {
			p := filepath.Join(addons, filepath.FromSlash(en.Path))
			switch {
			case en.Link:
				err = os.Symlink(checkout, p)
			case en.Dir:
				err = os.MkdirAll(p, 0o755)
			default:
				if err = os.MkdirAll(filepath.Dir(p), 0o755); err == nil {
					err = os.WriteFile(p, []byte(en.Content), 0o644)
				}
			}
			if err != nil {
				return err
			}
		}
		src := fstest.MapFS{"ForeverFriends.toc": &fstest.MapFile{Data: []byte(c.spec.Toc)}}
		for n, content := range c.spec.Files {
			src[n] = &fstest.MapFile{Data: []byte(content)}
		}
		var confirm func(string) bool
		if c.spec.Confirm != nil {
			answer := *c.spec.Confirm
			confirm = func(string) bool { return answer }
		}
		rep, err := install.Install(src, addons, false, confirm)
		kind, action, version := "", rep.Action, rep.Version
		switch {
		case err == nil:
		case errors.Is(err, install.ErrForeign):
			kind, action, version = "foreign", "", ""
		case strings.Contains(err.Error(), "does not carry"):
			kind, action, version = "missing", "", ""
		case strings.Contains(err.Error(), "not allowed") || strings.Contains(err.Error(), "no Version"):
			kind, action, version = "toc", "", ""
		default:
			kind, action, version = "io", "", ""
		}
		after := dumpTree(root)
		os.RemoveAll(root)
		out.put(stem+"/want.json", []byte(fmt.Sprintf(`{"action":%s,"version":%s,"error":%s,"after":%s}`+"\n",
			qs(action), qs(version), qs(kind), after)))
	}
	return nil
}

func genInstall(out files) error {
	genInstallToc(out)
	genInstallVersions(out)
	genClean(out)
	return genInstallState(out)
}
