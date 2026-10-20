exec 7>&1
exec >"$HOME/global-redirect.out" 2>&1
printf 'redirected-output\n'
exec >&7 2>&1
exec 7>&-
