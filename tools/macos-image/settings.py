# What a player sees when they open the image: the app, an arrow, Applications. Read by dmgbuild.
# The ground is one on which both of Finder's label colours, black and white, can be read.
app = defines["app"]  # noqa: F821
here = defines["here"]  # noqa: F821

format = "ULMO"
files = [(app, "Instagib Arena.app")]
symlinks = {"Applications": "/Applications"}
icon = here + "/../../crates/app/src/ship/icon/instagib.icns"
background = here + "/back.png"
window_rect = ((200, 180), (600, 408))
default_view = "icon-view"
show_status_bar = show_tab_view = show_toolbar = show_pathbar = show_sidebar = False
icon_size = 112
text_size = 13
icon_locations = {"Instagib Arena.app": (150, 175), "Applications": (450, 175)}
