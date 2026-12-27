#!/bin/bash
# Makes the short test videos and songs the car tests and hand checks use, and puts them on a
# connected emulator. Never run it with a real phone attached: it only talks to an emulator (-e).
# Usage: tools/test-media.sh [folder]     (needs ffmpeg and adb)
set -e
out=${1:-$(mktemp -d)}; mkdir -p "$out"/{Movies/Nature,Movies/Shows,Music}; cd "$out"
ff() { ffmpeg -hide_banner -loglevel error -y "$@"; }
video() { ff -f lavfi -i "$1=size=1280x720:rate=30" -f lavfi -i "sine=frequency=$3" -t "$4" -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac "$2"; }
video "gradients" "Movies/Nature/River Walk.mp4" 330 150 &
video "testsrc2" "Movies/Shows/Camp Night Episode 1.mp4" 440 90 &
video "testsrc2" "Movies/Shows/Camp Night Episode 2.mp4" 550 40 &
video "smptehdbars" "Movies/Shows/Camp Night Episode 10.mp4" 220 40 &
wait
printf '1\n00:00:01,000 --> 00:00:30,000\nWelcome to camp.\n\n2\n00:00:30,500 --> 00:01:20,000\nPut another log on the fire,\nwould you?\n' > "Movies/Shows/Camp Night Episode 1.en.srt"
ff -f lavfi -i "testsrc=size=1280x720:rate=30" -f lavfi -i sine=440 -f lavfi -i sine=880 -i "Movies/Shows/Camp Night Episode 1.en.srt" -t 80 -map 0:v -map 1:a -map 2:a -map 3:s \
  -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac -c:s srt -metadata:s:a:0 language=eng -metadata:s:a:1 language=spa -metadata:s:s:0 language=eng "Movies/Nature/Two Languages.mkv"
# Sound kinds many phones can't play by themselves (SoundTest.kt), and a video filmed sideways.
mkdir -p Movies/Sounds
sound() { ff -f lavfi -i "testsrc=size=640x360:rate=30" -f lavfi -i "sine=$1:sample_rate=48000" -t 20 -ac $2 -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a $3 -strict -2 "Movies/Sounds/$4"; }
sound 300 6 dca "Sound DTS.mkv" & sound 350 6 ac3 "Sound Dolby Digital.mkv" & sound 400 6 eac3 "Sound Dolby Digital Plus.mkv" &
sound 450 6 truehd "Sound Dolby TrueHD.mkv" &
sound 500 2 alac "Silent Apple Lossless.mov" & ff -f lavfi -i "sine=500:sample_rate=48000" -t 20 -ac 2 -c:a alac "Movies/Sounds/Sound Apple Lossless.m4a" &
wait
ff -display_rotation 90 -i "Movies/Shows/Camp Night Episode 2.mp4" -t 20 -c copy "Movies/Nature/Filmed Upright.mp4"
# The last line lasts longer than the video.
printf '1\n00:00:02,000 --> 00:00:05,000\nFrom two to five.\n\n2\n00:00:10,000 --> 00:00:13,000\nFrom ten to thirteen.\n\n3\n00:00:35,000 --> 00:02:00,000\nLonger than the video.\n' > "Movies/Shows/Camp Night Episode 2.en.srt"
cover() { ff -f lavfi -i "gradients=size=600x600:c0=$1:c1=$2:x0=0:y0=0:x1=600:y1=600" -frames:v 1 "$3"; }
cover 0x2A7D72 0xE0B86A c1.jpg; cover 0x4F2A7D 0xE06A9B c2.jpg; cover 0x1B3A5C 0x7DC8E0 c3.jpg
# song file tone seconds title artist album track year [cover]
song() { ff -f lavfi -i "sine=frequency=$2:duration=$3" ${9:+-i $9} -map 0:a ${9:+-map 1:v -c:v copy -disposition:v attached_pic} -id3v2_version 3 -c:a libmp3lame -b:a 96k \
  -metadata title="$4" -metadata artist="$5" -metadata album="$6" -metadata track="$7" -metadata date="$8" "Music/$1.mp3"; }
i=0; for t in "Kindling" "First Spark" "Slow Burn" "Coals" "Ash and Cedar"; do i=$((i+1)); song "embers $i" $((200+i*40)) $((20+i*9)) "$t" "The Embers" "Hearth Songs" $i 2024 c1.jpg & done
i=0; for t in "Tide Pool" "Lantern Fish" "Undertow"; do i=$((i+1)); song "pier $i" $((300+i*50)) 45 "$t" "Marina Vale" "Below the Pier" $i 2025 c3.jpg & done
i=0; for t in "Neon Rain" "Last Train"; do i=$((i+1)); song "city $i" $((400+i*50)) 45 "$t" "Night Desk" "City Hours" $i 2023 c2.jpg & done
song "porch" 180 1500 "Chapter One" "Ida Rowe" "The Long Porch" 1 2021 &
song "duet" 260 30 "Two Lanterns" "Fern | Moss 100%" "Duets" 1 2022 &
wait; rm c?.jpg
adb -e push Movies/. /sdcard/Movies/; adb -e push Music/. /sdcard/Music/
adb -e shell "content call --method scan_volume --uri content://media --arg external_primary" >/dev/null
echo "Ready: $out"
