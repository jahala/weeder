package rate

// Of is the share of an amount a percentage names.
func Of(amount, percent int) int {
	return amount * percent / 100
}
