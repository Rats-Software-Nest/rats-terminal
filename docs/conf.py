from pathlib import Path
import tomllib

project = "rats-terminal"
language = "pt_BR"
release = tomllib.loads((Path(__file__).resolve().parents[1] / "Cargo.toml").read_text())["package"]["version"]

extensions = ["myst_parser"]
myst_enable_extensions = ["attrs_inline"]
exclude_patterns = ["_build"]
html_theme = "alabaster"
html_static_path = ["_static"]
templates_path = ["_templates"]
pygments_style = "native"

font_family = "'Monaspice Xe Nerd Font Mono', monospace"
html_theme_options = {
    "base_bg": "#28211C",
    "base_text": "#EBDBB2",
    "body_bg": "#28211C",
    "body_text": "#EBDBB2",
    "code_bg": "#322A24",
    "code_text": "#EBDBB2",
    "footer_text": "#EBDBB2",
    "hr_border": "#50443A",
    "link": "#83A598",
    "link_hover": "#D79921",
    "pre_bg": "#322A24",
    "sidebar_header": "#D79921",
    "sidebar_link": "#83A598",
    "sidebar_link_underscore": "#50443A",
    "sidebar_list": "#EBDBB2",
    "sidebar_text": "#EBDBB2",
    "table_border": "#50443A",
    "font_family": font_family,
    "code_font_family": font_family,
}
