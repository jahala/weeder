class Order:
    def __init__(self, id):
        self.id = id
        self.total = id * 2
        self.lines = ["tea", "rice"]
        self.paid = False


def order(id):
    return Order(id)


def send(order, post):
    post(order.id)
