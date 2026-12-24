package casting

func Key(provider, model string) string {
	return provider + "{{weeder:control-00}}" + model
}
