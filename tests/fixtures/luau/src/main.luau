local area = require("./shapes")
local list = require("./list")

type Shape = { width: number, height: number }

local total = 0
for _, shape: Shape in { { width = 2, height = 3 }, { width = 4, height = 5 } } do
	total += area(shape)
end

local odd = {}
for i = 1, 6 do
	if i % 2 == 0 then
		continue
	end
	table.insert(odd, i)
end

local size = if total > 20 then "big" else "small"
return `{total} {size} {total // 3} {list.index(odd, 5)} {table.find(odd, 3)}`
