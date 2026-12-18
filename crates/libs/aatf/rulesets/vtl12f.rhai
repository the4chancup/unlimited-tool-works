// AATF ruleset, a Rhai script. Open it in the Ruleset editor to change it.
const RULESET = #{
    schema: 1,
    name: "/vt/ League 12 Friendlies",
    page: "https://implyingrigged.info/wiki//vt/_League_12_Friendlies",

    stats: #{
        rating: ["clearing"],
        at_most: [],
    },

    tiers: [
        #{ id: "gold", label: "Gold", count: 2,
           when: #{ height_min: 197, height_max: 197, ranges: #{ swerve: [99, 99] } },
           rate: 99, form: 8, injury_resistance: 1,
           stats: #{ place_kicking: 93, defensive_prowess: 55, ball_winning: 93,
                     speed: 93, explosive_power: 93, physical_contact: 93, stamina: 93 },
           weak_foot: #{ usage: 4, accuracy: 4 },
           cards: 8, min_cards: 3, free: #{ com: 3 }, a_positions: 1,
           name_color: "cc9900ff" },
        #{ id: "silver", label: "Silver", count: 3,
           when: #{ height_min: 192, height_max: 192, ranges: #{ swerve: [88, 88] } },
           rate: 88, form: 8, injury_resistance: 1,
           stats: #{ heading: 95, defensive_prowess: 66, jump: 95, tight_possession: 95 },
           weak_foot: #{ usage: 4, accuracy: 4 },
           cards: 8, min_cards: 3, free: #{ com: 2 }, a_positions: 1,
           name_color: "51bbc4ff" },
        #{ id: "regular", label: "Regular", count: 8,
           when: #{ height_min: 180, height_max: 180 },
           rate: 77, form: 4, injury_resistance: 1,
           stats: #{ attacking_prowess: 87, ball_control: 87, dribbling: 87,
                    low_pass: 87, lofted_pass: 87, finishing: 87,
                    place_kicking: 70, swerve: 87, ball_winning: 72,
                    kicking_power: 87, physical_contact: 72, jump: 72,
                    catching: 70, reflexes: 73, coverage: 73, stamina: 67,
                    tight_possession: 87, aggression: 95 },
           weak_foot: #{ usage: 4, accuracy: 4 },
           cards: 8, min_cards: 3, free: #{ com: 1 }, a_positions: 2 },
        #{ id: "buffed", label: "Buffed", count: 10,
           when: #{ height_min: 185, height_max: 185 },
           rate: 77, form: 4, injury_resistance: 1,
           stats: #{ attacking_prowess: 92, ball_control: 87, dribbling: 92,
                    low_pass: 87, lofted_pass: 87, finishing: 87,
                    place_kicking: 70, swerve: 87, defensive_prowess: 47,
                    ball_winning: 60, kicking_power: 92, speed: 92,
                    explosive_power: 92, body_control: 92, catching: 70,
                    reflexes: 73, coverage: 73, stamina: 62,
                    tight_possession: 87, aggression: 87 },
           weak_foot: #{ usage: 4, accuracy: 4 },
           cards: 8, min_cards: 3, free: #{ com: 1 }, a_positions: 2 },
    ],

    universal: #{
        registered_position_a: true, no_b_ratings: true, gk_not_second_a: true,
        captain_required: true,
        age: [15, 50], weight: #{ floor: 30, below: 129, above: 81 },
        min_goalkeepers: 2, max_skill_cards: 15, max_com_styles: 5,
    },

    specials: [
        #{ label: "The trick cards are free", then: #{ free_cards: [
            "scissors_feint", "flip_flap", "sombrero", "marseille_turn",
            "scotch_move", "crossover_turn", "step_on_skill", "heading",
            "heel_trick", "acrobatic_finishing", "first_time_shot", "rabona",
            "no_look_pass", "malicia"] } },
        #{ label: "The pass skills are free to non-medals",
           when: #{ tiers: ["regular", "buffed"] },
           then: #{ free_cards: ["one_touch_pass", "pinpoint_crossing"] } },
        #{ label: "The captain's Captaincy card is free",
           when: #{ captain: true }, then: #{ free_cards: ["captaincy"] } },
        #{ label: "Trickster is a free COM style",
           then: #{ free_cards: ["trickster"] } },
        #{ label: "Malicia is required", then: #{ require_cards: ["malicia"] } },
        #{ label: "The GK Penalty Specialist card is banned",
           when: #{ holds: ["gk_penalty_specialist"] },
           then: #{ forbid: "The GK Penalty Specialist card is banned" } },
        #{ label: "Regulars cannot be captain",
           when: #{ tiers: ["regular", "buffed"], captain: true },
           then: #{ forbid: "Regulars can't be captain" } },
        #{ label: "Medals cannot be goalkeepers",
           when: #{ tiers: ["gold", "silver"], positions: ["GK"] },
           then: #{ forbid: "Medals cannot play as GK" } },
        #{ label: "185cm players have no A at GK",
           when: #{ tiers: ["buffed"], rated_a_at: ["GK"] },
           then: #{ forbid: "185cm players may not have an A-position at GK" } },
        #{ label: "A goalkeeper's form is 8",
           when: #{ tiers: ["regular"], positions: ["GK"] },
           then: #{ form: 4 } },
        #{ label: "A goalkeeper has no second A position",
           when: #{ positions: ["GK"] },
           then: #{ max_a_positions: 1 } },
        #{ label: "Medals playing Goal Poacher, Box-to-Box or Anchor Man are 2/2 weak foot",
           when: #{ tiers: ["gold", "silver"],
                    playing_styles: ["goal_poacher", "box_to_box", "anchor_man"] },
           then: #{ weak_foot: #{ usage: 2, accuracy: 2 } } },
        #{ label: "A medal's A at CB is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["LB", "RB"], rated_a_at: ["CB"] },
           then: #{ a_positions: 1 } },
        #{ label: "A medal's A at LB is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["CB", "RB"], rated_a_at: ["LB"] },
           then: #{ a_positions: 1 } },
        #{ label: "A medal's A at RB is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["CB", "LB"], rated_a_at: ["RB"] },
           then: #{ a_positions: 1 } },
        #{ label: "A medal's A at DMF is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["CMF", "LMF", "RMF", "AMF"],
                    rated_a_at: ["DMF"] },
           then: #{ a_positions: 1 } },
        #{ label: "A medal's A at CMF is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["DMF", "LMF", "RMF", "AMF"],
                    rated_a_at: ["CMF"] },
           then: #{ a_positions: 1 } },
        #{ label: "A medal's A at LMF is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["DMF", "CMF", "RMF", "AMF"],
                    rated_a_at: ["LMF"] },
           then: #{ a_positions: 1 } },
        #{ label: "A medal's A at RMF is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["DMF", "CMF", "LMF", "AMF"],
                    rated_a_at: ["RMF"] },
           then: #{ a_positions: 1 } },
        #{ label: "A medal's A at AMF is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["DMF", "CMF", "LMF", "RMF"],
                    rated_a_at: ["AMF"] },
           then: #{ a_positions: 1 } },
        #{ label: "A medal's A at LWF is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["RWF", "SS", "CF"], rated_a_at: ["LWF"] },
           then: #{ a_positions: 1 } },
        #{ label: "A medal's A at RWF is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["LWF", "SS", "CF"], rated_a_at: ["RWF"] },
           then: #{ a_positions: 1 } },
        #{ label: "A medal's A at SS is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["LWF", "RWF", "CF"], rated_a_at: ["SS"] },
           then: #{ a_positions: 1 } },
        #{ label: "A medal's A at CF is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["LWF", "RWF", "SS"], rated_a_at: ["CF"] },
           then: #{ a_positions: 1 } },
    ],

    logo: "iVBORw0KGgoAAAANSUhEUgAAAFQAAABUCAYAAAAcaxDBAAABfWlDQ1BJQ0MgUHJvZmlsZQAAeJyVkTtLA0EUhb/dKIokCBpExGILtdJGRSxDFINgIMQIiVq4j7wguwm7CTYpBduAhY/GqIWNtbYWtoIg+ADxB4iVoo3IyiSBBCGCt5mPM3Mu954BuZrTTacjAKZVtKOhoBJPrCpdL3jx0ccAkqo7hfDyQoy29XmHJM7bCdGL/5XPSDo6SAoQ0At2EaQNYGazWBC8B/j1jGqAdAaM2/HEKkgPQtfq/Co4XWNZ9PTbsegcyH5ASbew1sJ6xjZBngZGDNMyQI7X2RBcFmzmSnpjTrGhN2mtLAsdGCbEImEiKGiUyJKjyARZLBQcooQItvEP1fwRSmjkyKKjME8eE7XmR/wBv7J1UlOT9U7eIHQ+u+77KHTtwHfFdb+OXPf7GDxPcGk1/fkqzH6Ap9LURg6hdwvOr5qatgsX2zD4WFBttSZ5ADmVgrdT8CWg/wZ61uq5Ne45uYdYGZauYf8AxtLQu95m7+7W3P5808jvB2gmcqKnAYXLAAAseElEQVR42tV9eXhU1fn/5z3nLrNPAglrIICAqCiLuBWVRWVxqUtVqigW/SlV27qg1rrUXWvrUqtWK1StiopU3EEF2eKCsiqCIrKTkIQkM5PMdrfz/v6YmTABtCpo+73Pc555kpvMvedz3+Xzvud9zyX89IfID5UfbY5QKFSmlOpGRH0AHEhEBwDYH4AH4AsAawCsYeavNU2rTiQSsT1cQwKgb7rGNx1nncVyxgwogPiHTo5+IhCpCEQuBo+ZDyGiIQAOBrAfgG5EVAbAR5S7Pead8yMiMDOYOQ2gnoi2MfM6Zv6MiJYkk8lVAJp3eYC067V/zIn+FBLZKiWmafbWdf0EAGOI6EgAHQrAFY48gJwbhCJgGWDK3zft6f+YeRuAD5VSs5j5vUwms+2b7uX/IqACgAqFQmUATgfwCwBHCyGCuwDn5fDJ4ZS7LyZmBWYXSjkABITQIUgCJIoA5xzOOeETxUArpWLMPB/Ay6lU6jUAqfyc+f8ioAUwjwbwnBCisghEL6e+QuS1kZRyoZQNpVwwA0QCmhaEYZQgEOyiPC9L6fR2cuxmKM8Cg0FEEEKHlDqI9PzXKwZabYQsAncVEZ3Z0tLy1Y8pqfQjgsl+v7+zlPITIURXZnYAiDyIxOzB87LwPAdCGPD7OyAY6qZCoZ4qEu3tRaN9vdLS/VQ43F35Ax2V8ixKpbeL5sQmEYt9JZsT60RzYr1MpjaJdKqaLCsGQEFKH6Q0ARDy4CoATESaUmpFMpk8BkBmp4T/7wNKRdI5SwgxhpldABoRwXWz8Dwbuh5GtKSf6tx5mNul63C3pORg1x/o4oVDGkBgQUA2C2SzYKLW+2SfH+QzAU8BygO1tKQomdwoGxuWaNu2zdd31H8kk8nNxOxA0wIQQgezAgCXiDTP855IpVKT8kzA+78AqAbADYVC1wsh7mFmD4AEAZ5rIRI9UHWvPNHt0eMUu7z8UDcQ0JXjAZEwhM8H+nq954WDTOk0o1NnQccOJbOiGzQiYOtW9qqq2KrZDs/nA1mW4G7dhMhmwZYFZgYlk42iunqRvmnja0ZN9VzNsnZA0/y7gnpuKpV64ccAdV8DKgF4oVBoGBHNKXBOIkGOk8KAQTdZQ4bclPH5pGIGXBcEuEilwEOHkjl6FJlz54rsoirYAwZAn3gBgsEgRPEFkinwjBlIffY5nIEDoJ84Rvlff5MzixezHQwSEUloWs5UN8WqtflzJwTr6hZKXQ+D2eM8WUgQ0VEtLS1r97U9pX3thPx+f1cp5UdE1A2AIpLCtuPoXvkL76RT/t2sFFi5LoFydIhIwLLAfftA+9WvEHQdYP1GOP0PhBEKQTiOQoEdMTN0PUcr6+vhSQ0ggKb8E8nNm+EZBpBjBgpghunTuWHHRu21V4+JOE48r/6eIiKhlFoWDAaH1dXV7VN7KvfhgyEAus/ne0UIMQCARySk52URDPXkE0bPSJpmWCnPJRIaiHLAEAHMIKmDhgyG4feDulVA0zRLtLSkkE4nkc6kkcmkkclm4NgeFCtEwjlkU2moqvdh2TYgBPLfKUAk4Tg2RUvKlKZ1wMaNL+tS6sjzWE8I0dW27Urbtl/ehzi0Vae9fDAqGAz+TQgxPOeESDIrKMU44qj7Mu1KO7ue4xKRtgsZB6QEki1Q1TXwAEVCAEoBhqFDSAmlVGu0ZJoGBBHyv+KaGniZNFjKIrJUmJwwkM161P/g8zJ9+lzoWFYC+etLZnaFEONDodANeTsq/1cA1QC4wWDwCinlpLYePY2DDr7S6dfv1Kxl5SRzj09DAi0t4FlvI6OUYM8DDMNEK+3Pq7sggqc8mKYJAHBd8FuzkMlkwPRNxosIngcaevRf0u3LDmXXbclrByQze0R0ZygUOgOAuy9AlfvCCYXD4Z8T0ZN5vieJBHleBpHoQTxq9EstYPGtJpsZ0DSQlQWXlUG0bw/NMECGocPnM3MBKBFKS0thmj4IImQy4GUr4Kz8FI6U3+wLCATPcxEI+FVpuyHq63UvGDmBFFR0QydKKee4rludnxP/NyRUAvACgcAgZn6mKItERIAQJpIt6+nLL5/26Qby7GmPAgSinJSm0+A5c5H1vNyElFKtAwA8zwOzgmKFbFbx2297WSurWIqdjqv4O4t/BoDqmgWa51kgEhCCCk+YiSgspfy33++vyKu/+KklVABQgUCgkxDibSFE5/yNCaUUbNuGrhtQykH1trla+7Khqqy8l+u6LkmZYylEBDBg22DbVrAsgpSA7QBKgXv1hKbrRLbtwnEcCAkYph+alHBdUvPmU2Z7rfCIiJIpYiJFUhbCTMB1PeRiMheBgM5rvnjV92HVpX4hNAgh4bouRMGL5ZxUKREdadv2C3vDTeXeeHTTNF8RQgwukPccrdFRUVGB+vo6BAIhsLJQXb1A79zlFFfX26lMxoOnJAggTfPQrZvQ+u5PWv/+acM0BW3aKNxUClxSutr84MMF5Pf7UFHRFdU1TfzyzOm09qt12LBhHa3fsFRGo1+ZBx6YMfr188vGxoCXSoGFAIVCHrVvLymbJTiuVOu//sioWnR+CMqGppuwrCwikQiy2SyklAUBcYUQlbqud7dte+YPFTb5A8AskPcpQojTC05I0zQ0Nzfj6quvxiOPPIJ3330XmzZthO0opFKN5Lnr9ZEjz3X79xfagIG1vlhcqLL2mqisnB5ZuOAB44P3n9AHDFDmwYcchE2bpGM7n5gTJ5whBg4+jNdvGJDauLkGv7/uTO25Z1/AS9Ono75ujVi2bK6Y9twjojmxRDvzrAP1WKyjG4uRGjZsSzAUejtQUZHU+x3g1+trn/V9unIe6UYQ8XgTjjnmGDw/bRo+WrwYmzdvRiAQgFKqAOogTdPIcZz5eYf7o6b7tHxi+KZIJMLhcNgJh8NcWlrKAPiUU07hTCbDzMxffPEFjxgxgi+7/HJ++NG/89R/TuHbbr+NTzv9ZJ7069P4xZeqM/f8mWO33HZrgVSzrmv8hxuu4nkL49Ybb33mBIOS7/nTQ+qGm7jxmefWZnv16sxExF27duBZb69x5s6vtocMGcQA+PgTfsZvvLXN+s0V3PjCS1VuOGxwaWmQR48exq++9gqXl3dgIuJDDjmEt23bxszMn3/+OXfo0IF1XedoNMqRSESFw2E3P7cLiuf8YzglDYAbCITPJxJ35Ig7SSklmpubcfDBB+Nf//oXfD4fkqkU+vXrh/seeBBKMaY99yyuveb3WLiwCt269cURR0z0Wlp8KhaD6tFjgDIMDQDBcVzcc/eD+OsD5xhNjSu1bFZB1zX4fCCAW/moYRCqq6W3dWsXq0fPLpBSoGrRx6ir+0x26wYRa9pMqZSDWCyF5hYPX63bgB076tGzZ0+88soryFgWnp02DV0rumHqP/+Jdu3bw3VdZDIZAiCEEArAP4LB4HHfl06J7wdmYLSm0VQphXJdV9i2TdlsFl26dsFjjz+Omtpa3HHX3Vi6bBlYKWhS4umnnsTijz5CNpvFHXfeiTPPPAudOvfkYDApMmkgEOimQiEfwuEQNC0nDK+/NhsXXXghPI/hOEkyDBAzQDnPjPbt20GIsGLVLJoaG6AUwzR1MOscjUDU1a4XSuXypUcddSS+WLMafr8f06dPR69evTBr1mxMOO88HH7YYfjyy7W4989/hmVZGDhoEJiZ4vE4AJi6rr8UCAQGfh/iL76jnXWj0ehg0zRftG3biMfjiEQi1LNnT3iei8cf/weWLV+Bo448En+86Ua8PfttkBDo06c3xp54IqSUsKwsbvzDH3DLLTfi5hvP0fz+daZhAFJ28iLREMafdwGmz3gBHTu2y0c5Ajnpj0HTQMwMKSWklDB9QfTuUy569IBsbk6DmdGjRxdEIn08ISBqata3BgMVFRVYvXo1nnrqKQwZMgSZrIX3q6oAAOvWfYUlS5fgtFNPxSOPPIpbb7sdD/3tYYz75TkCgBePx9sJIWb26tWr+3elU//JPkgi8vr06dNz06ZNr9i2XdKnb1/1y3POEb336w1mRv2OepS1b49MJouW5mYIIfDee3Oxo3Eyytu3xzHHHItXZs4EEeHr9V/j4osvQadOnZDJJCidjkmirm5FRYW5adM6dK142Jryz97aA/f/Ti6Yn5u0bTvQdTBIRywWg+d5+PCDZXhy6kVmXe12LF26Cu3bl+IPN/6Jt22rzJaXJ4zqbVsgpURZWRlC4RAu/fWvMW7cOABATU0NPv54MQBA13VMumQSopEITjv9dAwfPgw+08QFv5qIk085Wc55913v9dde67lhw4aZAE4AEPtP2alvE2NBRIqZyxobG2f37Nmz7xVXXuWddvrpcuWKFXj8sb9j2rRpOO7447B48WJ0r6zExg0bUVNTjXgshsGHHoqpU6agT5++WFS1CNlMBkcceSSuuPJKbNmyBY6dhGWtNFZ9ViUruoVFU2MDhAji749OpasnTxR99z8A/fv3x4knnYg335ymlZS0aCNHDqWBgwZj2PDhyGQsMEmc8Ysz8P8u/n+YP285/vX0Y3LEiLAxY8bzFIvF4fP7MWHCBTjwoIMwa9YszJ49G03xOJ575hkwM44++hgMHDQIq1evxuerV+PJqVNRW1uLd95+GzXVNTj00CFiwoQLXMM0KjZv3jx40qRJL3388ccKAC1cuJC/c/rulltu0W6//XaXmX2DBg2adfa4cSP69OnrvvvuO9qSTz5B1sriizVfAAAGDz4UY8aOxerVqzHksCG4+cYbAQB33nU3Zs+ahZHHHYdly5Zi1ltvAQAOPPBAGIaBIYcdjmOOOQp33Xkb7vnTX5HOpPHm6//G9Okz0bVrBY47/jh4noe6ujqsWP4R2rfvhP33PxCu50KQQPuy9tA0Hel0GsuXLcOG9V9Baoz7HngYhu7D0mVLsWb1ajQ2NCAQCGL8+eehd58+eOPV1/DUU0/C8zz89aG/4d8v/xuDBg5CY0MDnn9+GjRNw81/vAUHHnQQHn34YUSiEVw9ebJ74ujRWjqTeQ7A+QAwf/58bcSIEe63qjwzCyLi2267zQVgjD/vvKcnXPCrEc8/95x79113adFoCf76t4cRDIZxz913oGrRQvz81J8jEoli7px38ctzzkFpu3ZoTiSwcMECnDB6FN6bMxejx47Btm3bcOSRR6Fjp04Ih0Jobk7g0Ucex1dfbcL5550Ly7LgeR6EkKiu3oZn/vWvNjfa2Pg1vvrq629WJyHhWh6uveY6DDjkEBxw4EEYNXo0gsEQtm+vga7pCAaC+GTJJ/A8Dx06dEAkGkFdbS2GHj0Ul1x8MXIJHRc7djSgoqIbrrr6aui6jvvvu0/r3aevd8mkSef1738whh179LVEVMvMIh8hchsJZWZasGCBLCDOzGcvXrL0j/fefddBp53xC2/iBRMkM6Nz58546OFHYGVdXDP5CtTV1eLiSy7BmLEnYvoLL2D/A/rh81Wr8MrMmais7IFHHn0UmXQKAwcNRjAYBABs3rwJG9avR1NTEzRNQzAYzIeBBCFyqbrcauZO+1/4XXHhg1LAzlAzR6eICJ7nIZPJwHEc6LqOsrIy9O27P3Rdg1IK9Tsa8OILL6Bjp06wHRvV27ahsrIS9/7pTwCAMWPHIpNuRkNjHH+85Ta8MnMmFn/0IR75+2P420N/9aLRqJz060urRw4f9nsimlbArwAq5aVS5U/027B58z0PPfjgaSQEotESFWtqFP5AAH/OX3C/3r3h95ko6xDFsiWfoaUlCZ/Pjwcfegjz572HsWNPxLZt2zB27Fjst18vlESj+F87XNdD1rLwyceLEUs04y/3/gkff/wxAgEf5i9cpkxzP2/myw9o/Q7oQddMvgrnnHM+6urq8dyzzwCAFwgG5ZVXXoX/d8nFL/bs3n0yEdUUQC04Hr05nb7+5ZmvLL74ootOW7lypRo0aLAqKysTr736Kg4/7Ah06twFQgis//prXDLpN3jo3g+sydfcwADQrXs3hEJBnHnmmTj99NNw04034NDBg1ASjeYzRNw6lFLwPO8nHQUJLgxNCoSCAYwYMQKOY+PXl16OK668CsFgGNdec5lYufI9MWbsb536Hb9IJpOH25aVhOO4BWYghxw6RG3YsN676oorfrno/Q8WplKpLgVJles2bhy+6vPPX5jyjycuuPaayb7+/ft7j/79MZlIJEiTEv5AAF+s/QwjRx6HBfMXQEqJ7pVdkazt57Tr5MrTzxxFI4Yfj6pFizBu3Nno1LEjPM9rVU8hRKu6FoYQ4icdu16f82ZCCIG62lpcdeUVOPLIozBx4oVIpdKY9uzD4ogj+8gtWw9KT5hwtOb3NWjHHjsMS5ctQWNjI/583/00fPhwMeOlGdbKFSs6nHn2L7eahr54+PDhmiht127g0k+WHH7fX/5sO47DX3zxhXz99ddx5+234flpz+OkU4/H1x92t4cOPt/tWtEBnuchmWxCRf/P/A88eLOY/dY7mHD+eGTSKfTs0QOe50FK2cbm/a8dRASZX1o57rjjcOihh+L2227FNZOvht/vx5/+fD/i8SGZcARi08ap5o4djQgEo/jDDTdBahKvzHwZtu3gN7/7nfbLc8/h+trabQAwfPhwJiEEVnz62Zu/vfzykxYtWtgaYv3++hvQ94BKvPGvzV7HhrsSh54CXez/t3AyLrl7+XHevX+9WFu+fDEcx0UkEsEnn3yC3r17tz75vV6byUvWnjP83Jp03puj8PAXL16MUaNGASCk0yn07HUIRh6/MNH/oBK47p+jt9x8Cx77xzNItjRh8tVXIpvN4v4HH1R1dXWkPK9+5YoV+8+dOzfRSkOZudcbb70Vj0ajnhBCBYNBfmfOPB5yxCFciqHudUdz02+PcJqeuz+eeuJaTvTvcG0WAty+fTkLIfi6667jn+pQSv0o3ztx4kQWQnBZeQfWdPDQY+7OXnk1N7w4I5Z+YspjPGDAwVxEkfikk092b7jxRgYwKS9AEgCoQFCTGetXf33g/qduuvEGl4i0gQMH4Yorr8Llv70IQ9s/kRnU4YJMcxqIexu0d6p/FnGRAliD41gYM2YMunXrlsusC9GmnnNXVfumc4Xz6XQalZWVuP7662GaZisdQpHda25uxt13342Ghgb4/f69ktZCUnzdunWYP38+TNMPz8vC7+/Mp56xuFmT5e4BBzhmZeW80NuzX8XUKf+E1KQ3deqT8v2qqtenTn3iVNd1W5lSgTpJAPhy3fqZo8eMYQD22BNPVPPmL+T9+vTgqL+7uuSgmsQNR3Hj0Mpbs76g4GikHUfCUY5GSlgKjYuKBfZqCCEYAP/6179mZmbXdVkpxUop9jyPXdfls846q83f7ouhaTpHoyUcDkc4Gm3Hfp/GI0b+LXPzLdxwzLBnUp07V/Bf7rufn3zqafXc8y94v7/+D40AKpmZipMmGgC+9dZbOX/i0ssv/83RJ554UnlpaSl+99vLsX1rA5SepCX1d/tP1h5ubsluETYrCJUC4IEZ8IcEiHx7XM4UpEEIs1Bb1BqNZLPZ3WwtM0PTNAQCATz++OPo1q0bbrjhBriu2+pIJk+ejBkzZqCsrAzpdLr1XPGhlILf74eUslUjiAQ8L4vcag3t4VYVHDsJEKA8Actykck0ULwZct3ae/yNjdW47tpr0a/f/oqI5Jo1a/4IYDMRtamPol3CTrV5c/Uol7y+fSp7XCY12S/gD7BiTzADp7ZblPTp7dWHiesCSbVFMIpWG4s+c1NgEGnIujsoZW0mTfjByHHQ8vJy9OzZsw2oSikYhoHGxkasXbsW4XAYzc3NmDJlCiZOnAgAuP/++3HNNdegXbt2rUntcDgM27bbRFE+nw/r1q1DPB7POzcB180gHN6PDaOEW0Hdk89jgIREONzbO+bYh9Kfffqwb/nSP5o+fykA5WWzWem67kc33XTTsbfddhvvWmpOu0hIawgVCoXOklK+pJTyCFI6aEYXcYJ3RunbzWSAbeEJpTGgU84c7zYYQmqccRvF7NWnh+tb3hemXgrHyaJdu3Z49dVXceihh8JxnFZJklKisbERF1xwAd566y2UlJQgm81i9uzZiMViOOussxCNRtHU1ITx48fjscceQzgcbuW9nudB13XMmzcP48aNQyaTgaaZsLJNqOh2snfC6BeTmhZUzC59e1kXIxDUVE31Wv31V38WZrZyEwIzEXnMfExLS8vHe0rl7fatL730kozFYmLSpElOKBR6UwhxEjN7BCFtTmKE/Ffm4OD4jG26RLoG1gDSc8aDC2BquU8WCoYhuCmzTXtj1fHhpLWBDD2MZDKB3r37YM6cOaioqGh1PAWnk0wmcfbZZ2P27NkIh8OIRCLwPA+pVAotLS0YP348nnzySRiGsdv/fvnllxg1ahTq6moRCIRhWXGUthusTvn5ey3BYMRzXUX/KU/M7EFqEm/POie8aeOLmmGUgNnziEh6nvf3VCp1+TeVQtK3rbsHg8GDhRCfADAIglykqVQdos5QVS1a0K/gU4ABsAZAF4AOQCpAE4DIfSrpwmdqvC2+wpj1xdiQoxIw9CBisUYce+yxeOONNxAOh3OlNkK0AXXcuHGYNWsWovl8QCKRwPjx4/HUU09B1/XWvy181tfXY/To0fjss88QjZbCsloQCFTwiSfPSZaX93Jsu1BbpfawaKEACDC7ME2N16+fZ7779slBKXUwsyIiUkrtYOZDUqlUfVFnyXdKMDMA6ThOrWEYnYUQRzBYSZiiRWyigNMF3VOHOa7rESEfFRWsScGIcu6TWMBRDrUPdPXCxoG8IfayrthFKBjBl2u/xJYtW3D66ae3IfRKKZimidNOOw1r167FihUrYFkWLrroIkyZMgW6rrc+gIKEWpaFc889F1VVVSgtbQfbTkPTgjh+9Muprl0OdmzboXwdflFpAe0mW7lqQKKqRb8JNjevFVL6ALCiXEHULclkck6hOO77ZuwpP8FVRDSRiPyUbzBokVvlftYER3NMhqV2ggcUAVtk5FnCdR3qFOnnaqKMNsVe0wgSgWAAS5YsgWVZOOGEE9qk7gqgnnXWWejQoQPGjRuHm2++udXeFjhtQTovu+wyTJ8+HaXt2sF1HCjl4dhhT6X79h1lZbMOCaF/B07qwjQlb9gwx/x0xd2mrvvBrBQAwcwbksnkxflVUP4hSyAMQLquGzcMo70QYmhBSpNiC4W4F1d4gxxXeURZATg7L0O8O7AECddzqSJymGN7rtzWMkdK8sPnMzFv3jyUl5fjiCOOyCeZRStgRITDDjsMAwYMKKJA1Bo6apqGO++8E/fddx9KSkqhPAXHacFhR9yXHTR4Yiabdb8TmDunLOj9968OJuJrhJT+Vulk5htt2/5wb9aUiqV0LRFdSEQ+AkHBoYxokH2cX9lUkH6PgGz++aGoG0gVSSoATzFVlox04tktel36I6HLIHRdw+zZszFgwAAccMABrXVHxVJYUPECmK7rQtM0PPvss7jqqqsQDocBCFhWHAf3n2z/7Gd/TFm2t1s96rc5IsOQXFOzxFix7HaflAbyHSSSmTcmk8lL0UZsftgysgIgstnsFmaenuNUSukIokEuE1u1+boBMBdQYwBpAE25QUmAsgBlAGQBsgRgM5QFjOg6JVkRGu1l3SZo0gAR4cILL8SyZcugaRo8z2uTGcrXILWRzHnz5uGyyy6Dz+eDEBqyVgy9Kn/pHn3kfSnXApFH36MhkUEErP3yGdNxmpHj6+D8A/wHgGShXWhfFDoQMz+Rr2MSgGAPGazTXzB4TwzZy1++CUACQCoHLLIAshLK8qArqU7o+mKynTlIZZ04fL4AEokEzj33XGzZsqU1vfZNGaI1a9ZgwoQJcBwHhuFD1oqhU9kwNfLop5PwwOx4ICVy9/IfW2gVpKZxPNEgt22dpWmaD4BiAFIpFfc877kim7DXhQ4eAKTT6eUAPmyVUvajWr6nJahOSEjwnu7YyQMaA9CSl14LoKyEm3YpTCXeCV1eTAW0CracFoRDEaxbtw7nnXcempubd0umKKUgpUR9fT3OPXc8amtrEQyEkLUSiIYO4ON/9kLSJ02lbJdIScAFSOUGVH4mjD2GnboGbN3yrp5MbiYpTeSrmwHgjUwmU/1du0XE96jSY2Z+vvCgBAykxFbaor2n6wB/47U4L5kxAPGdZkBYGuykQ51kX2dkh2fTkoKw3DRKS0pRVVWFSZMm7bZ0QUTIZrOYMGECPv10JaKRKLJ2C3x6Bz7+8BeTpcHOrmO5RKzlwPPyNt0FyCsCdTczQHBd0OZNrxm5kznXkbff0/bAsfZJOSNLKWuJ6KIchRLKoywJMqmP8wvLAxN92/PhvMRaOx0XQcJxHSo3e7o+2R1b0m/pihWCwSCWLl2KbDaLUaNGtdpTIQQuvfRSzJgxA6Wl7eC6NiT5MHLgM+kenYfaluUQCb0tWFxst/LVzFx8WkHXJScS1dqypbf4mB3KRSUQzLw+lUpdn7/zfVospgCITCZTTUQLcqqgWLKJevGRbKZ6Kb+Z6+6y5JhX/yYAzYDISLhpoKf+c8svOrKCA89ViEaj+Mtf/oJHHnkEmqZBSok77rgDU6dORUlJSW4BTlkI+3upyrIxtp1RJJQEOdgpncWqXiSx5Bad9xQkATU1VVomvZ2EMApUCQDeRK4v9DvX3WvftyEWwOsATmUwJAykxDbarn2k93NOzVpQ3y6lxYedf+4ZgEKAa7SQgp1regWDQAiFQpg8eTJ69+6NeDyOW2+9FZFIJGdXc6vgUMqBY6fJMAI5Di7yHFjmSY8ouvOiz8LfAATlANVb5uoKXiE0kXkz88YPKqD9HlLKtm3P03U9SUQhQLCCQ9VygdbPOfUHpMvz9tUGyC9ayxWZGbbtwDRNSCkxYcIEKKXy9EjAsizomrGzz8MVO4HDTv5LIg8sF50rqDzlaKbQJNLNLbJ+x2Itxz0V59V9UyqV+rho7vu84FYBIMuyNgFYmlMJVpJ11MoPtAxsQT+0glrlGQDnPK5pmujYsSPS6TR8Ph/S6TQsy4JhGMhkMujSpQukltdCzpsRZ6cD2s0hubucy5sC9hg6wPU7lmvJ5AaSwldIhADAwjz5+15tNuIH1uS/kzfoLGEiIdaKRrlK0wHmvWmZLKwdeR7uu+8+HHLIIYjFYvD5fDBNE/F4HMOGDcMdd9yBbCa7M1NfAMsuArbYq+dBpYK3bz3HIAa2b6/SXC9TaAgTeS1556foU1J5cj2Xc2sakqCxTc3YLj/QxHfjvv9x+TiTzaJfv36YNm0a9t9/fzQ2NqKxsRH9+/fH008/ja5du8KyrZyJ4F1AdPcwdnVKhU8lYGdBtfVVWm7lIGcclFLNSqlF35XM7w2gDACZTGYVM6/Lb+7BBEKN9r7ufuO6wvdUAymRSCTQt29fVFVVYerUqXjkkUcwZ84cdO7cGS0tLZBCtqVjThGwu/7s7TIcAK4HDYLjiU1arPlzuYu6L8mTefq+Nkz7AYBKABYzLwCwP0MpyaZoFCtEihpFgNsrBbXXbaSF0LO8vBwXXXTRbgt5uzEGbrta0Marq/zvRPGOTgxNA+rqF2sZqw6GHspvqUEAMKe4HP7Hbk2kfNJiTn43GlGgT/VypaYVJ0v2QfVIcdHXnlY4wflgoSCR9i62dFeJLeKp7AK1Oz7UuC1dUp7nzf++3n1vAC3Y0cXMnNiZLMmiVn6g0Y9Uh1Sol9o9awOQVUi8fAOw3i7gugApDdmMJxoSy6QUWmG7HmLmDZlMZtUPsZ97AyjloiZemd9fRREI9XKJ5gDfndx/x8qO4tFmp7GChUvlU4TWTl7bCqZdFO7m7SnbHjQPnGheL5sz64QQJhiqYD8/+r7R0b7oRpb5JtVFeQPAGpuIic9FiuqFhNhrtd81qVwYxd3JrTIUy4WxlM6nCQvgFoB1dwHVZUgFNMY/02y3CSKXhC6YsgV7s33IDwWU85LyYU5alBAwkRLVVCeXaPJ7mp9cPUzb3FowGAQRwbZtZLNZ2LbdaldDoVDR3zLY9oD4zvwAZYryr1aRtFo7gWUbqI1/IHcJNx2l1Cc/1H7+EC/fxo4y8+fMnACpqIDGCg7tkCvk/u5J3xHIHIg6BEwuZwGzVSpvvvlmKKVQV1cH13UhpUQgEECPHj3yUZMJxVlIDsCPIHsMcNYD2SIHZBAgHwAdYC/3WQjkSGmwPYgdqWWaIJmr8ACRYrU5lUqt/6H2c28A5YIdDYVCa4no8ALRT1K15O/wPBgKBjRWAG2RS40vjKfNLBpJQAMRMGvWrNwNalqbtaWqqioIIRAMhqBYR5pq6HPjOV9v50wrwD5lKxCnPJAlgSAAfx5Yr1A/oCA0gYwdp6zTQIJ0MJiJAFb8ad5giJ9aQgvmwmPmFQAOB5gFJJrFOpFzTNo3SqWAhAHB27TlxnLjXt9WOVtzqQU+EQWgwbZtCCFai8qKPb6maTAMAyCGLnywVSPN913g/9R4wDzY+a11kDUxq0Oy7bpECS0HTwFYE1AuQ5rgZnuLyHh1lLOfzLmt3XjJ3u7iqO3tnk9EtDxvyUiwjhaxWWSoQQS4bDeCz3ChQ2OLXPGheWtwtf6o4VAcPlECcqOINzeDCOjQoQN69+6Nnj17okOHDvD5fLBtG01NTdiyZQu+/vprVFdXw3EcBPwB+M1SJLBaLDQv8n+tvWj8LPtAuot3kGPBI7Jlzn62mgGGYCCeXSttboZBQTCUzDOHlXuj7nsLKOeXc1fpus4ASQGNs9RAzWKrCHtlnle0WQ3DhQGNG8Vm7T3/r4I1coH0UwQmlyIej6GkpARnn30WTj31VBx11FGorKz8xtLy+vp6LF++HK+//jrefPNNbN26FcFgGH49jBrMka8HRoR/Zj2YOcQen7Ghcl0KGZFzTj6AwkDMWSMZbsEhETOnPM9bu7eA0j7YzrKciNYAVEYgZVNSjMw8lz7Y+WXWgksEDQwXJjSuliuNtwNnBpPYQAFZhlS6GSDgnHPOwRVXXIGBAwfukTrtGpIWH9u2bcMTTzyBxx9/DA0NjSiNtoftpeGRhSHWXdaR1u/TDlR+ogIMD5ou8ZZvXHgjZmgGogqkhFLq82QyOTjPB37wHqNibyU0mUw2MPMGyvNRhocGuTyfrVStklkjPzNmBU4NpbGZArI9YokG9OzVEzNnzsRTTz2FgQMH7gZgocW7eBQTfs/zUFFRgdtvvx3z5s3HqFGj0BRvgCZM6AjiE/N6c7H5p4AJwQxutd+241JcfSkF9EKGCUS0Ng+m2BsJ3Rf7Nild14cKIQbk9vMVIim2ik7uGK+EO3oEgYSo1WYFTgmlaBP5tVI0xRswZswYvPzyyxg8eHDrIhwAVNdsRyweRyQcRjyRQHXNdvh9fjTFYmhsbEIkHMb2ujokEs2IRiOta/WdOnXCuHHjkEwmsWDBfPh8fkg2sFV7R/NzT3T1BjoePPJB8qfG4/6vjRd0CbOwfkTM/JJt2wu/rRDsJwPUNM2uRHQSwEpAEzY10UbjdSOi+nM71Uu97T83XCc+EAFZhqZ4A0477TS89NJLaNeuXWtJTUEiU6k0arbXwuczUVdXD9fz0KljB2zfXouWZBIdysuxvbYWqXQGHcvL2xSXSSkxZsyYXAb83Xfg9wUABrZpc/Wu3li3hLuoReYfQ0t9t5qStWKLJ4joL7Ztr9vbLYX3xX5vbJpmAsDlOXVhFjDIQiNt1t8ytmpVRo2cK00ZRizRiKFDh+Lll19GMBhsLakpLgALBANIpdNobm6BYoVelZUwTROxeByKGeVl7ZFIJAAA5WXtW/+vuFNk5MiRaGxoxKKqRQj6w7A5gQb5mb5Rf9dYY/xd19lf0GwvXyPf0NLS8vs8F/ivbtXGAIRt2w2GYYCIRuQLRD0JQzBsxOUXQic/bNtCj8oemDlzJjp27NgqUbsmQoQQaGlJIpVOQ9d1dOzQAUIINMVicFwX5WVlaIrH4XkK5WVlbTJQxfH+iBEjsHTpUny17kv4jQiS2EwxuUoYHClczStS79/Ztv3R3trPfbWZoAIgksnk7QAuZOYkEUmGcgHBOodBIheT9+vXD+V5NZVStjbWFsAkIiSamxFPJFBaUgLHcbC9tu47M5lCNFUIU8877zwoxWAoSPigcxgMxQC7ecmsBfDzlpaWJ/fVxqz7Ks+mAMiWlpanlFLDlVLLc3WETAzPU0ohFAphzpw5OOKII/DMM8+0xueFZoOCc6mu2Q4pJSq6dkEkHMaOhgakMxkIIXejUIWfCx3OhQe1fft2XHfddbjmmmsQCARyqb9cuOvlt2XXlFJzbNse2tLS8tbeOqIf8yjocCAcDt8VDoet/KZSbjgc9iKRCBuGwVJKHjFiBL/66qttWg0ty+LmlhbOZLPMzGzbDieTKbZtm7OWxal0mpVSnMlmOZVOs+u67Hle6//X19fzvffey7169WIAHAgEOBKJcCgU8grXD4VCsWAweHWRMEn8jx+tUu/3+w8Ph8PvRSIRLgAbjUZVNBplKSVrmsYjR47k6dOnczKZbNN7Weig2/XwPK8NiMzMmzZt4rvuuov79OnDANjn83FJSQlHIhGvaKcwDgaDM8Lh8P4/gobip3glRuuTD4fDvwqFQl8VJrYrsFJKHjx4MN9zzz385Zdf7gag67rsum6b39uOw/Pnz+dJkyZx165d9whkOBwuSOjyUCh06o+wVfJ/5dUVhX7KklAodBkR/ZaIOhXeuCByG3mKTCYD27ZRVlaG4cOH44wzzsDw4cPRuXPnNl/4+eefY9asWXjttdewfPlyZLNZBAIBGIYBlRfpwhsWlFIbANyfTCan5tPMYm+Sx/9Lb6tpbZIKBAKdpZSXAri4CFglhGAiEo7jUCqVAhGhe/fuGDJkCMaOHYu6ujq88847WLVqFWKxWGtPqBCC80CKwktAlFLriegxIcQ/E4lEfNd7+L/+tppd38Dg5Zc4OgohzgcwEbn3JhWok5fPMgnLsiiTycA0zda9QwKBADRNy7fOK1ChGD63iLcEwBRd11+KxWKJ4mjup3j1z08N6B6BBeALhUKjmfkCIjpBCBEq4qUq39xFecA5D5woiowaAbzFzM+kUqn5Rer8kwL53wT0m4CFaZo9NU07Ob/R62FEFCqusy96OVUcwPtE9IrnebPT6fT2XfMLPzWQ/wuA7gpsm1axYDB4EIBRRHQCgKOIyFVKVRHRu47jzLEsa/0evPZ/DcjC8f8BKP2eYrKnj8IAAAAASUVORK5CYII=",
};

// ==== CUSTOM CHECKS: optional, hand-written; the Ruleset editor keeps this section as it is ====
// What the schema cannot carry: the goalkeeper maximum (min_goalkeepers is a floor), and the
// 185cm players' registered positions, which no 180cm player may share.
fn custom_checks(team) {
    let found = [];
    let goalkeepers = 0;
    for player in team.players {
        if player.position == "GK" { goalkeepers += 1; }
    }
    if goalkeepers > 2 {
        found.push(#{ kind: "Custom", text: "More than two goalkeepers" });
    }
    let positions = [];
    for player in team.players {
        if player.height == 185 && player.position != () {
            positions.push(player.position);
        }
    }
    for player in team.players {
        if player.height == 180 && player.position in positions {
            found.push(#{ kind: "Custom",
                          text: "A 180cm player shares a 185cm player's registered position",
                          slot: player.slot });
        }
    }
    found
}
