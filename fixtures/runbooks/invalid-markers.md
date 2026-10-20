# Invalid declarations

```bash hermetic:step name=missing-id
true
```

```zsh hermetic:step id=wrong-shell
true
```

```bash hermetic:step id=extra extra=value
true
```

```bash hermetic:unknown id=marker-like
true
```
