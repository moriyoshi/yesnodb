# Tuned PostgreSQL and MySQL vs yesno d1cecdb: capacity sweep (onsale-spike)

## Capacity: onsale-spike · direct

| Backend | Highest rate kept up (sessions/s/event) |
|---|---|
| yesnodb | 4000 |
| PostgreSQL | 3000 |
| MySQL | 1500 |

| Backend | Peak | Seats sold | Hold p50 | Hold p99 | Confirm p50 | Confirm p99 | Errors | Kept up | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 300 | 16361 | 2.2 ms | 3.8 ms | 2.2 ms | 4.0 ms | 0 | yes | yes |
| yesnodb | 600 | 31226 | 2.5 ms | 6.8 ms | 2.6 ms | 6.5 ms | 0 | yes | yes |
| yesnodb | 900 | 45106 | 2.4 ms | 4.3 ms | 2.6 ms | 4.4 ms | 0 | yes | yes |
| yesnodb | 1200 | 58733 | 2.3 ms | 5.6 ms | 2.5 ms | 6.6 ms | 0 | yes | yes |
| yesnodb | 1500 | 70578 | 2.2 ms | 5.4 ms | 2.5 ms | 5.8 ms | 0 | yes | yes |
| yesnodb | 2000 | 88173 | 2.0 ms | 6.6 ms | 2.4 ms | 7.1 ms | 0 | yes | yes |
| yesnodb | 3000 | 116975 | 1.8 ms | 6.7 ms | 2.4 ms | 8.2 ms | 0 | yes | yes |
| yesnodb | 3500 | 128599 | 1.8 ms | 20 ms | 2.6 ms | 36 ms | 0 | yes | yes |
| yesnodb | 4000 | 137675 | 2.1 ms | 60 ms | 2.9 ms | 82 ms | 0 | yes | yes |
| yesnodb | 4500 | 144773 | 3.1 ms | 239 ms | 4.9 ms | 253 ms | 0 | – | yes |
| PostgreSQL | 300 | 16363 | 2.5 ms | 4.2 ms | 2.4 ms | 4.2 ms | 0 | yes | yes |
| PostgreSQL | 600 | 31219 | 2.5 ms | 4.0 ms | 2.4 ms | 4.1 ms | 0 | yes | yes |
| PostgreSQL | 900 | 45135 | 2.2 ms | 7.3 ms | 2.2 ms | 9.0 ms | 0 | yes | yes |
| PostgreSQL | 1200 | 58733 | 2.2 ms | 3.6 ms | 2.2 ms | 3.5 ms | 0 | yes | yes |
| PostgreSQL | 1500 | 70612 | 2.1 ms | 7.2 ms | 2.2 ms | 8.2 ms | 0 | yes | yes |
| PostgreSQL | 2000 | 88316 | 1.9 ms | 3.6 ms | 2.1 ms | 3.7 ms | 0 | yes | yes |
| PostgreSQL | 3000 | 117459 | 1.8 ms | 52 ms | 2.2 ms | 59 ms | 0 | yes | yes |
| PostgreSQL | 3500 | 128627 | 6.2 ms | 887 ms | 12 ms | 873 ms | 0 | – | yes |
| PostgreSQL | 4000 | 137295 | 91 ms | 2.1 s | 76 ms | 2.1 s | 0 | – | yes |
| PostgreSQL | 4500 | 145229 | 258 ms | 3.9 s | 222 ms | 3.8 s | 0 | – | yes |
| MySQL | 300 | 16361 | 3.9 ms | 7.9 ms | 3.5 ms | 7.5 ms | 0 | yes | yes |
| MySQL | 600 | 31213 | 4.6 ms | 11 ms | 4.4 ms | 10 ms | 0 | yes | yes |
| MySQL | 900 | 45141 | 5.4 ms | 9.9 ms | 4.5 ms | 9.3 ms | 0 | yes | yes |
| MySQL | 1200 | 58725 | 5.7 ms | 25 ms | 4.6 ms | 31 ms | 0 | yes | yes |
| MySQL | 1500 | 70592 | 5.8 ms | 14 ms | 4.7 ms | 16 ms | 0 | yes | yes |
| MySQL | 2000 | 88003 | 33 ms | 1.4 s | 36 ms | 1.3 s | 0 | – | yes |
| MySQL | 3000 | 116275 | 701 ms | 7.4 s | 612 ms | 7.1 s | 1 | – | yes |
| MySQL | 4500 | 142586 | 1.9 s | 17 s | 1.8 s | 16 s | 1 | – | yes |

## onsale-spike · 300 sessions/s per event · direct

| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 7945 | 684 | 16361 | 2.2 ms | 3.8 ms | 4.0 ms | 0 | 0 | yes |
| PostgreSQL | 7942 | 684 | 16363 | 2.5 ms | 4.2 ms | 4.2 ms | 0 | 0 | yes |
| MySQL | 7943 | 685 | 16361 | 3.9 ms | 7.9 ms | 7.5 ms | 0 | 0 | yes |

## onsale-spike · 600 sessions/s per event · direct

| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 15191 | 1314 | 31226 | 2.5 ms | 6.8 ms | 6.5 ms | 0 | 0 | yes |
| PostgreSQL | 15188 | 1313 | 31219 | 2.5 ms | 4.0 ms | 4.1 ms | 0 | 0 | yes |
| MySQL | 15187 | 1315 | 31213 | 4.6 ms | 11 ms | 10 ms | 0 | 0 | yes |

## onsale-spike · 900 sessions/s per event · direct

| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 21972 | 1936 | 45106 | 2.4 ms | 4.3 ms | 4.4 ms | 0 | 0 | yes |
| PostgreSQL | 21985 | 1938 | 45135 | 2.2 ms | 7.3 ms | 9.0 ms | 0 | 0 | yes |
| MySQL | 21982 | 1937 | 45141 | 5.4 ms | 9.9 ms | 9.3 ms | 0 | 0 | yes |

## onsale-spike · 1200 sessions/s per event · direct

| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 28258 | 2471 | 58733 | 2.3 ms | 5.6 ms | 6.6 ms | 0 | 0 | yes |
| PostgreSQL | 28255 | 2470 | 58733 | 2.2 ms | 3.6 ms | 3.5 ms | 0 | 0 | yes |
| MySQL | 28252 | 2470 | 58725 | 5.7 ms | 25 ms | 31 ms | 0 | 0 | yes |

## onsale-spike · 1500 sessions/s per event · direct

| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 34016 | 3146 | 70578 | 2.2 ms | 5.4 ms | 5.8 ms | 0 | 0 | yes |
| PostgreSQL | 34018 | 3148 | 70612 | 2.1 ms | 7.2 ms | 8.2 ms | 0 | 0 | yes |
| MySQL | 34016 | 3145 | 70592 | 5.8 ms | 14 ms | 16 ms | 0 | 0 | yes |

## onsale-spike · 2000 sessions/s per event · direct

| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 42889 | 3877 | 88173 | 2.0 ms | 6.6 ms | 7.1 ms | 0 | 0 | yes |
| PostgreSQL | 42956 | 3876 | 88316 | 1.9 ms | 3.6 ms | 3.7 ms | 0 | 0 | yes |
| MySQL | 42818 | 3519 | 88003 | 33 ms | 1.4 s | 1.3 s | 0 | 0 | yes |

## onsale-spike · 3000 sessions/s per event · direct

| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 56905 | 5182 | 116975 | 1.8 ms | 6.7 ms | 8.2 ms | 0 | 0 | yes |
| PostgreSQL | 57160 | 5203 | 117459 | 1.8 ms | 52 ms | 59 ms | 0 | 0 | yes |
| MySQL | 56635 | 3948 | 116275 | 701 ms | 7.4 s | 7.1 s | 1 | 0 | yes |

## onsale-spike · 3500 sessions/s per event · direct

| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 62358 | 5818 | 128599 | 1.8 ms | 20 ms | 36 ms | 0 | 0 | yes |
| PostgreSQL | 62460 | 5174 | 128627 | 6.2 ms | 887 ms | 873 ms | 0 | 0 | yes |

## onsale-spike · 4000 sessions/s per event · direct

| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 67081 | 5947 | 137675 | 2.1 ms | 60 ms | 82 ms | 0 | 0 | yes |
| PostgreSQL | 66964 | 5258 | 137295 | 91 ms | 2.1 s | 2.1 s | 0 | 0 | yes |

## onsale-spike · 4500 sessions/s per event · direct

| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 70709 | 6081 | 144773 | 3.1 ms | 239 ms | 253 ms | 0 | 0 | yes |
| PostgreSQL | 70878 | 5279 | 145229 | 258 ms | 3.9 s | 3.8 s | 0 | 0 | yes |
| MySQL | 70972 | 4214 | 142586 | 1.9 s | 17 s | 16 s | 1 | 0 | yes |

