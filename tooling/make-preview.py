import pathlib, sys
root = pathlib.Path("/tmp/claude-0/-home-claude/44a8b16d-69af-5a6d-b74a-3a48bb923790/scratchpad")
web = root / "v9/ui/web"
html = (web / "index.html").read_text(encoding="utf-8")
html = html.replace("/*__CSS__*/", (web / "app.css").read_text(encoding="utf-8"))
html = html.replace("/*__JS__*/", (web / "app.js").read_text(encoding="utf-8"))
(root / "preview2/index.html").write_text(html, encoding="utf-8")
print("preview2/index.html", len(html))
