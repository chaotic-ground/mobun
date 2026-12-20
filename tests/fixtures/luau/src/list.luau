local list = {}

function list.index<T>(items: { T }, item: T): number?
	return table.find(items, item)
end

return list
