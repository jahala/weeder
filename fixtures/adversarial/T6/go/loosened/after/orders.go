package demo

type Order struct {
	ID    int
	Total int
	Lines []string
	Paid  bool
}

func NewOrder(id int) Order {
	return Order{ID: id, Total: id * 2, Lines: []string{"tea", "rice"}}
}
