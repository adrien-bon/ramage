# Interface strings. Markup uses square brackets; { } belongs to Fluent.

iron-price = The [icon=iron/] [term=iron_price]iron[/term] price rises by [b][gold]+{ $pct }%[/gold][/b].
iron-price-breakdown = Military demand [green]+{ $military }%[/green], [term=road_danger]dangerous roads[/term] [red]+{ $roads }%[/red].
stock = { $count ->
    [0] [b]No[/b] crates of [icon=wheat/] wheat left.
    [one] [b]One[/b] crate of [icon=wheat/] wheat left.
   *[other] [b]{ $count }[/b] crates of [icon=wheat/] wheat left.
}

# Tooltips of terms: `tooltip-<term value>`.
tooltip-iron_price = [b]Iron[/b]: used by smiths and armies. The war drives its price up.
tooltip-road_danger = [b]Roads[/b]: bandits make every trip [red]riskier[/red].
tooltip-wheat = [icon=wheat/] [b]Wheat[/b]: bread for the town, sold by the crate.

hud-title = [b]Market of Valdor[/b]
hud-purse = Purse: [icon=gold/] [b][gold]{ $gold }[/gold][/b]
hud-help = [small][b]L[/b]: language   [b]R[/b]: talk to the merchant again[/small]
