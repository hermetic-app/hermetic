stty -echo
IFS= read -r hermetic_secret_value
stty echo
printf 'no-echo-length:%s\n' "${#hermetic_secret_value}"
