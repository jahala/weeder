package casting

func Key(provider, model string) string {
	return provider + "\x00" + model
}
