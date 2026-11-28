/** Stock Opname: counting the shelves and posting the differences. */
export const opname = {
  "opname.description":
    "Count what is on the shelves, then post: each difference becomes an Opname movement.",
  "opname.new": "New opname",
  "opname.number": "Number",
  "opname.date": "Date",
  "opname.countedItems": "Items counted",
  "opname.differenceValue": "Difference value",
  "opname.emptyTitle": "No stock opnames yet",
  "opname.emptyDescription":
    "Start one to count your stock and correct the system's numbers.",
  "opname.draft": "Draft",
  "opname.posted": "Posted",
  "opname.draftHelp":
    "Type what you counted; leave an item blank if you didn't count it. Posting adjusts the stock.",
  "opname.postedOn":
    "Posted {date}. The stock was adjusted by the differences.",
  "opname.saveDraft": "Save draft",
  "opname.saved": "Draft saved",
  "opname.post": "Post",
  "opname.allCategories": "All categories",
  "opname.systemQty": "System",
  "opname.counted": "Counted",
  "opname.countedFor": "Counted {name}",
  "opname.difference": "Difference",
  "opname.changing": {
    one: "{count} item will change",
    other: "{count} items will change",
  },
  "opname.invalidCounts": {
    one: "{count} count isn't a valid number for its unit.",
    other: "{count} counts aren't valid numbers for their units.",
  },
  "opname.postTitle": "Post {number}?",
  "opname.postQuestion": {
    one: "{count} item's stock will be set to what you counted. A posted opname can't change.",
    other:
      "{count} items' stock will be set to what you counted. A posted opname can't change.",
  },
  "opname.postedToast": "Stock opname posted",
  "opname.deleteTitle": "Delete {number}?",
  "opname.deleteQuestion": "The draft and its counts will be deleted.",
  "opname.deleted": "Draft deleted",
} as const
