@echo off
cargo build --release
copy ".\target\release\infinite_arrows.dll" "C:\Program Files (x86)\Steam\steamapps\common\ELDEN RING\Game\mod_dll\infinite-arrows\"