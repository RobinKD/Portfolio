# Starts the application on fictitious data and waits until its window shows an interface. A window
# that stays blank has very few colours.
{
  lib,
  runCommand,
  dbus,
  imagemagick,
  xvfb-run,
  portfolio,
}:
runCommand "portfolio-starts"
  {
    nativeBuildInputs = [
      dbus
      imagemagick
      portfolio
      xvfb-run
    ];
    script = ''
      ${lib.getExe portfolio} --demo &
      for _ in $(seq 60); do
        sleep 1
        kill -0 $! || exit 1
        import -window root screen.png
        colours=$(identify -format %k screen.png)
        if [ "$colours" -gt 100 ]; then
          kill $!
          exit 0
        fi
      done
      echo "The window is still blank after a minute"
      exit 1
    '';
    passAsFile = [ "script" ];
  }
  ''
    export HOME=$PWD
    xvfb-run -s "-screen 0 1280x760x24" \
      dbus-run-session --config-file=${dbus}/share/dbus-1/session.conf -- bash "$scriptPath"
    cp screen.png $out
  ''
