def kind(text):
    return "query" if text.startswith("select") else "unread"
