# Interface strings. Markup uses square brackets; { } belongs to Fluent.

iron-price = The [term=iron_price]iron[/term] price rises[icon=iron/] by [b][gold]+{ $pct }%[/gold][/b].
iron-price-breakdown = Military demand [green]+{ $military }%[/green], [term=road_danger]dangerous roads[/term] [red]+{ $roads }%[/red].
    .tooltip = [b]Iron[/b]: used by smiths and armies.
stock = { $count ->
    [one] [b]One[/b] crate of [icon=wheat/]wheat left.
   *[other] [b]{ $count }[/b] crates of [icon=wheat/]wheat left.
}
greeting = Welcome, { $name }! Your purse holds [icon=gold/] [b]{ $gold }[/b].

# Tooltips of terms: `tooltip-<term value>`.
tooltip-iron_price = [b]Iron[/b]: used by smiths and armies. Its price follows the war.
tooltip-road_danger = [b]Roads[/b]: bandits make every trip [red]riskier[/red].
tooltip-wheat = [b]Wheat[/b][icon=wheat/]: bread for the town, sold by the crate.

# Heads-up display of the `fluent-yarn` example.
hud-title = [b]Market of Valdor[/b]
hud-purse = Purse: [b][gold]{ $gold }[/gold][/b][icon=gold/]
hud-help = [small][b]L[/b]: language   [b]R[/b]: talk to the merchant again[/small]
