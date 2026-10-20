trap 'printf "trap-observed\\n"' USR1
kill -USR1 $$
trap - USR1
