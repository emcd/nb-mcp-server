# nb-mcp-server

[![Tests Status](https://github.com/emcd/nb-mcp-server/actions/workflows/tester.yaml/badge.svg?branch=master&event=push)](https://github.com/emcd/nb-mcp-server/actions/workflows/tester.yaml)
[![Project License](https://img.shields.io/github/license/emcd/nb-mcp-server)](https://github.com/emcd/nb-mcp-server/blob/master/LICENSE)
[![Package Version](https://img.shields.io/crates/v/nb-mcp-server)](https://crates.io/crates/nb-mcp-server/)
[![Documentation](https://docs.rs/nb-mcp-server/badge.svg)](https://docs.rs/nb-mcp-server/)

📓 **MCP server for [nb](https://github.com/xwmx/nb) notebooks, offering LLM-friendly tools for note-taking.**

Note content travels as JSON arguments, so shell backtick
escaping never corrupts it. The server is bound to a default
notebook that operations use unless a call names another,
keeping per-project context predictable for agents, and every
write lands as an atomic Git commit in the notebook
repository. The `nb` CLI itself is not needed at runtime.

## Key Features ⭐

- **Typed tools for the whole notebook surface:** notes, todos and
  checklist tasks, bookmarks, folders, search, and file/URL import,
  each with a strict parameter schema.
- **Safe body editing:** fingerprint-guarded replacements and
  anchored line edits reject stale writes instead of overwriting
  changes you have not just read.
- **Structured, sanitized results:** reads return typed envelopes
  and failures are plain-language diagnostics with recovery hints;
  no internal type names leak into responses.
- **Operator-controlled policies:** notebook store selection,
  commit signing, top-level notes, automatic notebook creation,
  network access, and LFS handling are all explicit server flags
  with environment equivalents.
- **Faithful `nb` storage:** notebooks follow the `nb` store layout
  and history, so the CLI and this server interoperate on the same
  repositories.

## Installation 📦

The executable is named `nb-mcp`. Install it from crates.io:

```sh
cargo install nb-mcp-server
```

Prebuilt binaries are attached to each
[GitHub release](https://github.com/emcd/nb-mcp-server/releases).

Prerequisites: Git, since notebook repositories are Git
repositories. Optional: `pandoc` 2.15 or later enables HTML-to-Markdown
conversion for URL imports, and `git-lfs` enables LFS-backed binary
imports.

## Usage 💡

The server speaks MCP over stdio. Point your MCP client at the
binary and select the default notebook:

```json
{
  "mcpServers": {
    "nb": {
      "command": "nb-mcp",
      "args": ["--notebook", "myproject"]
    }
  }
}
```

The default notebook can also come from `NB_MCP_NOTEBOOK`; any
command may override it per call. Essential flags:
`--allow-top-level-notes` permits notes at the notebook root
instead of requiring a folder, `--no-create-notebook` disables
automatic creation of missing notebooks, `--allow-commit-signing`
defers signing to your git configuration, `--allow-network` permits
URL imports from trusted sources, and `--nbrc-mode` selects how the
notebook store is resolved. Run `nb-mcp --help` for the full list,
and `nb-mcp --show-paths` to print the resolved notebook path.

The first-class tools fall into four groups:

- **Notes:** `add`, `show`, `delete`, `move`, `list`, `search`,
  `import`, `bookmark`
- **Todos and tasks:** `todo`, `do`, `undo`, `tasks`, `todos`
- **Body editing:** `replace_note_body`, `edit_note_substring`,
  `edit_note_lines`, `retitle_note`, `edit_note_tags`,
  `show_note_lines`, `search_note_lines`
- **Organization:** `folders`, `mkdir`, `notebooks`, `status`

A multiplexed `nb` tool with `nb.<command>` subcommands remains as a
compact compatibility surface routing to the same handlers.

## Documentation 📚

- [Usage guide](https://github.com/emcd/nb-mcp-server/blob/master/documentation/usage.md):
  full tool reference, result and error contracts, notebook/store
  configuration, signing, and import rules.
- [Changelog](https://github.com/emcd/nb-mcp-server/blob/master/CHANGELOG.md):
  release history and upgrade notes.
- [API documentation on docs.rs](https://docs.rs/nb-mcp-server)

## Contribution 🤝

Contribution to this project is welcome! However, it must follow the [code of
conduct](https://emcd.github.io/documentation-common/v1/sphinx-html/common/conduct.html)
for the project.

Please file bug reports and feature requests in the [issue
tracker](https://github.com/emcd/nb-mcp-server/issues) or submit
[pull requests](https://github.com/emcd/nb-mcp-server/pulls) to
improve the source code or documentation.

For development guidance and standards, please see the [development
guide](https://emcd.github.io/documentation-common/v1/sphinx-html/common/contribution.html).

## Additional Indicia

[![Last Commit](https://img.shields.io/github/last-commit/emcd/nb-mcp-server)](https://github.com/emcd/nb-mcp-server/)
[![Copier](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/copier-org/copier/master/img/badge/badge-grayscale-inverted-border-orange.json)](https://github.com/copier-org/copier)
[![pre-commit](https://img.shields.io/badge/pre--commit-enabled-brightgreen?logo=pre-commit)](https://github.com/pre-commit/pre-commit)
[![Rust](https://img.shields.io/badge/language-Rust-orange?logo=rust)](https://www.rust-lang.org/)
[![Downloads](https://img.shields.io/crates/d/nb-mcp-server)](https://crates.io/crates/nb-mcp-server/)

## Other Projects by This Author 🌟

* [agentmux](https://github.com/emcd/agentmux/) ([agentmux](https://crates.io/crates/agentmux/) on crates.io)

  📡 Provides **relays for inter-agent communication** and a single pane of glass for managing multiple agent harness sessions.

* [cistella](https://github.com/emcd/cistella/) ([cistella](https://crates.io/crates/cistella/) on crates.io)

  🧺 A **sandboxing application** which **isolates agent sessions** via various technologies.

* [python-accretive](https://github.com/emcd/python-accretive/) ([accretive](https://pypi.org/project/accretive/) on PyPI)

  🌌 A Python library package which provides **accretive data structures** - collections which can grow but never shrink.

* [python-classcore](https://github.com/emcd/python-classcore/) ([classcore](https://pypi.org/project/classcore/) on PyPI)

  🏭 A Python library package which provides **foundational class factories and decorators** for providing classes with attributes immutability and concealment and other custom behaviors.

* [python-detextive](https://github.com/emcd/python-detextive/) ([detextive](https://pypi.org/project/detextive/) on PyPI)

  🕵️ A Python library which provides consolidated text detection capabilities for reliable content analysis. Offers MIME type detection, character set detection, and line separator processing.

* [python-dynadoc](https://github.com/emcd/python-dynadoc/) ([dynadoc](https://pypi.org/project/dynadoc/) on PyPI)

  📝 A Python library package which bridges the gap between **rich annotations** and **automatic documentation generation** with configurable renderers and support for reusable fragments.

* [python-falsifier](https://github.com/emcd/python-falsifier/) ([falsifier](https://pypi.org/project/falsifier/) on PyPI)

  🎭 A very simple Python library package which provides a **base class for falsey objects** - objects that evaluate to `False` in boolean contexts.

* [python-frigid](https://github.com/emcd/python-frigid/) ([frigid](https://pypi.org/project/frigid/) on PyPI)

  🔒 A Python library package which provides **immutable data structures** - collections which cannot be modified after creation.

* [python-ictr](https://github.com/emcd/python-ictr/) ([ictr](https://pypi.org/project/ictr/) on PyPI)

  🪶 **Non-Intrusive Debugging** - A Python library which provides flavored traces, configuration hierarchies, customized outputs, and ready-made recipes for logging and debug printing.

## License 📄

This project is licensed under the terms of the Apache-2.0 license.
