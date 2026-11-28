use kemxtri_inventory::{
    CategoryDto, Inventory, InventoryError, ItemInput, StockDirection, StockMovementInput,
};
use kemxtri_kernel::clock::SystemClock;
use rusqlite::{Connection, params};

fn category(name: &str) -> CategoryDto {
    CategoryDto {
        name: name.into(),
        description: " Description ".into(),
        parent: None,
    }
}

fn move_stock(
    inventory: &Inventory<'_>,
    id: &str,
    direction: StockDirection,
    quantity: u32,
) -> Result<(), InventoryError> {
    inventory.record_stock_movement(
        id,
        StockMovementInput {
            direction,
            quantity,
            note: "  Test movement  ".into(),
        },
    )
}

#[test]
fn upgrades_existing_items_and_records_stock_in_and_out() {
    let conn = Connection::open_in_memory().unwrap();
    let old_id = "019ac1a0-0000-7000-8000-000000000004";
    conn.execute_batch(kemxtri_inventory::migrations()[0].1)
        .unwrap();
    conn.execute(
        "INSERT INTO inventory_items VALUES (?1, 'Custom paper', 'custom paper',
            'Custom Materials', 'custom materials', 10, 10)",
        params![old_id],
    )
    .unwrap();
    conn.execute_batch(kemxtri_inventory::migrations()[1].1)
        .unwrap();
    conn.execute_batch(kemxtri_inventory::migrations()[2].1)
        .unwrap();
    conn.execute_batch(kemxtri_inventory::migrations()[3].1)
        .unwrap();
    conn.execute_batch(kemxtri_inventory::migrations()[4].1)
        .unwrap();
    conn.execute("UPDATE inventory_categories SET description = 'Print stock', uom = 'sheet' WHERE category_key = 'material'", []).unwrap();
    conn.execute_batch(kemxtri_inventory::migrations()[5].1)
        .unwrap();
    conn.execute_batch(kemxtri_inventory::migrations()[6].1)
        .unwrap();
    conn.execute_batch(kemxtri_inventory::migrations()[7].1)
        .unwrap();

    let inventory = Inventory::new(&conn, &SystemClock);
    let categories = inventory.list_categories().unwrap();
    assert_eq!(categories[1].description, "Print stock");
    assert_eq!(
        inventory
            .list_categories()
            .unwrap()
            .iter()
            .map(|category| category.name.as_str())
            .collect::<Vec<_>>(),
        ["Custom Materials", "Material"]
    );
    let items = inventory.list_items().unwrap();
    assert_eq!(items.len(), 4);
    assert!(items.iter().all(|item| item.uom == "pcs"));
    assert!(items.iter().all(|item| item.specifications.is_empty()));
    assert!(items.iter().all(|item| item.stock_on_hand == 0));
    assert!(inventory.list_stock_movements().unwrap().is_empty());
    move_stock(&inventory, old_id, StockDirection::In, 20).unwrap();
    move_stock(&inventory, old_id, StockDirection::Out, 7).unwrap();

    let items = inventory.list_items().unwrap();
    assert_eq!(
        items
            .iter()
            .find(|item| item.id == old_id)
            .unwrap()
            .stock_on_hand,
        13
    );
    let history = inventory.list_stock_movements().unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].direction, StockDirection::Out);
    assert_eq!(history[0].quantity, 7);
    assert_eq!(history[0].balance_after, 13);
    assert_eq!(history[0].note, "Test movement");
    assert_eq!(history[1].direction, StockDirection::In);
    assert_eq!(history[1].balance_after, 20);
}

#[test]
fn rejects_invalid_movements_without_changing_stock_or_history() {
    let conn = Connection::open_in_memory().unwrap();
    for (_, sql) in kemxtri_inventory::migrations() {
        conn.execute_batch(sql).unwrap();
    }
    let inventory = Inventory::new(&conn, &SystemClock);
    let id = &inventory.list_items().unwrap()[0].id;
    assert_eq!(
        move_stock(&inventory, id, StockDirection::In, 0),
        Err(InventoryError::InvalidStockQuantity)
    );
    assert_eq!(
        move_stock(&inventory, id, StockDirection::Out, 1),
        Err(InventoryError::InsufficientStock { available: 0 })
    );
    assert!(matches!(
        inventory.record_stock_movement(
            id,
            StockMovementInput {
                direction: StockDirection::In,
                quantity: 1,
                note: "a".repeat(161),
            },
        ),
        Err(InventoryError::Invalid { field: "note", .. })
    ));
    move_stock(&inventory, id, StockDirection::In, u32::MAX).unwrap();
    assert_eq!(
        move_stock(&inventory, id, StockDirection::In, 1),
        Err(InventoryError::StockOverflow)
    );
    assert_eq!(inventory.list_items().unwrap()[0].stock_on_hand, u32::MAX);
    assert_eq!(inventory.list_stock_movements().unwrap().len(), 1);
}

#[test]
fn bulk_delete_is_atomic_and_history_survives_item_changes() {
    let conn = Connection::open_in_memory().unwrap();
    for (_, sql) in kemxtri_inventory::migrations() {
        conn.execute_batch(sql).unwrap();
    }
    let inventory = Inventory::new(&conn, &SystemClock);
    let items = inventory.list_items().unwrap();
    let id = &items[0].id;
    let selected = [items[1].id.clone(), id.clone()];
    move_stock(&inventory, id, StockDirection::In, 2).unwrap();
    assert!(matches!(
        inventory.delete_items(&selected),
        Err(InventoryError::ItemInStock { .. })
    ));
    assert_eq!(inventory.list_items().unwrap().len(), 3);
    inventory.add_category(category("New category")).unwrap();
    let item = inventory
        .update_item(
            id,
            ItemInput {
                specifications: " A4, 150 gsm ".into(),
                uom: "sheet".into(),
                name: "New name".into(),
                category: "New category".into(),
            },
        )
        .unwrap();
    assert_eq!(item.stock_on_hand, 2);
    assert_eq!(item.specifications, "A4, 150 gsm");
    assert_eq!(
        inventory
            .list_items()
            .unwrap()
            .iter()
            .find(|row| row.id == *id)
            .unwrap()
            .uom,
        "sheet"
    );
    move_stock(&inventory, id, StockDirection::Out, 2).unwrap();
    inventory.delete_items(&selected).unwrap();
    assert_eq!(inventory.list_items().unwrap().len(), 1);
    let history = inventory.list_stock_movements().unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].item_name, "New name");
    assert_eq!(history[0].item_category, "New category");
    assert_eq!(history[0].balance_after, 0);
    assert_eq!(history[1].item_name, items[0].name);
    assert_eq!(history[1].item_category, items[0].category);
}

#[test]
fn categories_exist_independently_of_items() {
    let conn = Connection::open_in_memory().unwrap();
    for (_, sql) in kemxtri_inventory::migrations() {
        conn.execute_batch(sql).unwrap();
    }
    let inventory = Inventory::new(&conn, &SystemClock);
    let input = ItemInput {
        specifications: " 25 mm wide ".into(),
        uom: " roll ".into(),
        name: "Tape".into(),
        category: " supplies ".into(),
    };
    assert_eq!(
        inventory.add_item(input.clone()),
        Err(InventoryError::UnknownCategory)
    );
    let input_category = category(" Supplies ");
    assert!(matches!(
        inventory.add_category(CategoryDto {
            description: " ".into(),
            ..input_category.clone()
        }),
        Err(InventoryError::Invalid {
            field: "description",
            ..
        })
    ));
    inventory.add_category(input_category).unwrap();
    let categories = inventory.list_categories().unwrap();
    assert_eq!(categories[0].name, "Material");
    assert_eq!(categories[1].name, "Supplies");
    assert_eq!(categories[1].description, "Description");
    assert_eq!(
        inventory.add_category(category("supplies")),
        Err(InventoryError::DuplicateCategory)
    );
    assert!(matches!(
        inventory.add_item(ItemInput {
            uom: "unknown".into(),
            ..input.clone()
        }),
        Err(InventoryError::Invalid { field: "uom", .. })
    ));
    let item = inventory.add_item(input).unwrap();
    assert_eq!(item.category, "Supplies");
    assert_eq!(item.uom, "roll");
    assert_eq!(item.specifications, "25 mm wide");
    inventory.add_category(category("Empty")).unwrap();
    assert_eq!(
        inventory.update_category("Supplies", category("Empty")),
        Err(InventoryError::DuplicateCategory)
    );
    inventory
        .update_category("supplies", category("Tools"))
        .unwrap();
    assert_eq!(
        inventory
            .list_items()
            .unwrap()
            .iter()
            .find(|row| row.id == item.id)
            .unwrap()
            .category,
        "Tools"
    );
    assert_eq!(
        inventory.delete_categories(&["Empty".into(), "Tools".into()]),
        Err(InventoryError::CategoryInUse {
            name: "Tools".into()
        })
    );
    assert!(
        inventory
            .list_categories()
            .unwrap()
            .iter()
            .any(|category| category.name == "Empty")
    );
    assert_eq!(
        inventory.delete_categories(&["Material".into()]),
        Err(InventoryError::ReservedCategory)
    );
    assert_eq!(
        inventory.update_category("Material", category("Paper")),
        Err(InventoryError::ReservedCategory)
    );
    inventory.delete_items(&[item.id]).unwrap();
    inventory
        .delete_categories(&["Empty".into(), "Tools".into()])
        .unwrap();
    assert_eq!(
        inventory.list_categories().unwrap().as_slice(),
        &categories[..1]
    );
}

#[test]
fn subcategories_keep_their_parent_and_material_scope() {
    let mut conn = Connection::open_in_memory().unwrap();
    conn.execute_batch("PRAGMA foreign_keys=ON").unwrap();
    for (_, sql) in kemxtri_inventory::migrations() {
        conn.execute_batch(sql).unwrap();
    }
    let inventory = Inventory::new(&conn, &SystemClock);
    inventory.add_category(category("Supplies")).unwrap();
    inventory
        .add_category(CategoryDto {
            parent: Some("Supplies".into()),
            ..category("Tape")
        })
        .unwrap();
    assert_eq!(
        inventory.add_category(CategoryDto {
            parent: Some("Tape".into()),
            ..category("Nested")
        }),
        Err(InventoryError::InvalidParentCategory)
    );
    inventory
        .update_category("Supplies", category("Tools"))
        .unwrap();
    let categories = inventory.list_categories().unwrap();
    let tape = categories
        .iter()
        .find(|category| category.name == "Tape")
        .unwrap();
    assert_eq!(tape.parent.as_deref(), Some("Tools"));
    inventory
        .update_category(
            "Tape",
            CategoryDto {
                parent: Some("Material".into()),
                ..category("Tape")
            },
        )
        .unwrap();
    assert_eq!(
        inventory
            .list_categories()
            .unwrap()
            .iter()
            .find(|category| category.name == "Tape")
            .unwrap()
            .parent
            .as_deref(),
        Some("Material")
    );
    inventory
        .update_category(
            "Tape",
            CategoryDto {
                parent: Some("Tools".into()),
                ..category("Tape")
            },
        )
        .unwrap();
    assert!(matches!(
        inventory.delete_categories(&["Tools".into()]),
        Err(InventoryError::CategoryHasChildren { .. })
    ));
    inventory
        .add_category(CategoryDto {
            parent: Some("Material".into()),
            ..category("Special paper")
        })
        .unwrap();
    let paper = ItemInput {
        name: "Special paper rolls".into(),
        category: "Special paper".into(),
        uom: "roll".into(),
        specifications: String::new(),
    };
    let item = inventory.add_item(paper.clone()).unwrap();
    assert!(matches!(
        inventory.add_item(ItemInput {
            category: "Material".into(),
            ..paper
        }),
        Err(InventoryError::Duplicate { .. })
    ));
    move_stock(&inventory, &item.id, StockDirection::In, 10).unwrap();
    let tx = conn.transaction().unwrap();
    Inventory::sync_wristband_stock(&tx, &SystemClock, "new", None, (&item.name, 2), "Test")
        .unwrap();
    tx.commit().unwrap();
    assert_eq!(
        Inventory::new(&conn, &SystemClock)
            .list_items()
            .unwrap()
            .iter()
            .find(|row| row.id == item.id)
            .unwrap()
            .stock_on_hand,
        8
    );
}

#[test]
fn wristband_stock_tracks_only_applied_quantities_and_rolls_back_failed_swaps() {
    let mut conn = Connection::open_in_memory().unwrap();
    for (_, sql) in kemxtri_inventory::migrations() {
        conn.execute_batch(sql).unwrap();
    }
    let inventory = Inventory::new(&conn, &SystemClock);
    let id = inventory.list_items().unwrap()[0].id.clone();
    move_stock(&inventory, &id, StockDirection::In, 100).unwrap();
    let mut apply = |id: &str, before, after| {
        let tx = conn.transaction().unwrap();
        Inventory::sync_wristband_stock(&tx, &SystemClock, id, before, after, "Wristband test")?;
        tx.commit()?;
        Ok::<_, InventoryError>(())
    };

    apply("new", None, ("Art Paper", 30)).unwrap();
    apply("new", Some(("art paper", 30)), ("Art Paper", 45)).unwrap();
    apply("new", Some(("Art Paper", 45)), ("Art Paper", 45)).unwrap();
    apply("new", Some(("Art Paper", 45)), ("Art Paper", 20)).unwrap();
    assert_eq!(
        apply("new", Some(("Art Paper", 20)), ("LMO Paper", 20)),
        Err(InventoryError::InsufficientStock { available: 0 }),
    );
    apply("old", Some(("Art Paper", 50)), ("Art Paper", 60)).unwrap();
    apply("old", Some(("Art Paper", 60)), ("Art Paper", 25)).unwrap();
    apply("old", Some(("Art Paper", 25)), ("Art Paper", 20)).unwrap();

    let inventory = Inventory::new(&conn, &SystemClock);
    let history = inventory.list_stock_movements().unwrap();
    assert_eq!(history.len(), 6);
    assert_eq!(history[0].quantity, 10);
    assert_eq!(inventory.list_items().unwrap()[0].stock_on_hand, 80);
}
